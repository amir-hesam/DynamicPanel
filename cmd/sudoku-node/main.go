package main

import (
	"crypto/sha256"
	"encoding/hex"
	"encoding/json"
	"flag"
	"fmt"
	"io"
	"log"
	"net"
	"net/http"
	"os"
	"os/signal"
	"strings"
	"sync"
	"sync/atomic"
	"syscall"
	"time"

	"github.com/metacubex/mihomo/transport/socks5"
	"github.com/metacubex/mihomo/transport/sudoku"
	sudokucrypto "github.com/metacubex/mihomo/transport/sudoku/crypto"
	"github.com/metacubex/mihomo/transport/sudoku/tsudoku"
	"github.com/metacubex/mihomo/transport/sudoku/tsudoku/session"
)

type userTraffic struct {
	tx atomic.Int64
	rx atomic.Int64
}

type countingConn struct {
	net.Conn
	stats *userTraffic
}

func (c *countingConn) Read(p []byte) (int, error) {
	n, err := c.Conn.Read(p)
	if n > 0 {
		c.stats.rx.Add(int64(n))
	}
	return n, err
}

func (c *countingConn) Write(p []byte) (int, error) {
	n, err := c.Conn.Write(p)
	if n > 0 {
		c.stats.tx.Add(int64(n))
	}
	return n, err
}

func userHashFromHexKey(keyHex string) string {
	b, err := hex.DecodeString(strings.TrimSpace(keyHex))
	if err != nil || len(b) == 0 {
		sum := sha256.Sum256([]byte(strings.TrimSpace(keyHex)))
		return hex.EncodeToString(sum[:8])
	}
	sum := sha256.Sum256(b)
	return hex.EncodeToString(sum[:8])
}

type InboundSpec struct {
	Tag          string   `json:"tag"`
	Version      int      `json:"version"` // 1 or 2
	Listen       string   `json:"listen"`
	Key          string   `json:"key"`
	AEADMethod   string   `json:"aead_method,omitempty"`
	TableType    string   `json:"table_type,omitempty"`
	CustomTable  string   `json:"custom_table,omitempty"`
	CustomTables []string `json:"custom_tables,omitempty"`
	PaddingRate  float64  `json:"padding_rate,omitempty"`
	PureDownlink *bool    `json:"enable_pure_downlink,omitempty"`
	HTTPMaskMode string   `json:"http_mask_mode,omitempty"`
	DisableMask  bool     `json:"disable_http_mask,omitempty"`
	PathRoot     string   `json:"path_root,omitempty"`
	Fallback     string   `json:"fallback,omitempty"`
	UDPMode      string   `json:"udp_mode,omitempty"`
}

type UserSpec struct {
	Username string `json:"username"`
	Version  int    `json:"version"` // 1 or 2
	Key      string `json:"key"`     // v1 split private key, or v2 credential
}

type NodeManager struct {
	mu        sync.RWMutex
	v1Servers map[string]*v1Server
	v2Servers map[string]*v2Server
	stats     map[string]*userTraffic
}

func NewNodeManager() *NodeManager {
	return &NodeManager{
		v1Servers: make(map[string]*v1Server),
		v2Servers: make(map[string]*v2Server),
		stats:     make(map[string]*userTraffic),
	}
}

func (m *NodeManager) statsFor(username string) *userTraffic {
	m.mu.Lock()
	defer m.mu.Unlock()
	st, ok := m.stats[username]
	if !ok {
		st = &userTraffic{}
		m.stats[username] = st
	}
	return st
}

func (m *NodeManager) StartInbound(spec InboundSpec) error {
	m.mu.Lock()
	defer m.mu.Unlock()
	if spec.Version == 2 {
		if old, ok := m.v2Servers[spec.Tag]; ok {
			_ = old.Close()
			delete(m.v2Servers, spec.Tag)
		}
		srv, err := newV2Server(spec, m.statsFor)
		if err != nil {
			return err
		}
		m.v2Servers[spec.Tag] = srv
		return nil
	}
	if old, ok := m.v1Servers[spec.Tag]; ok {
		_ = old.Close()
		delete(m.v1Servers, spec.Tag)
	}
	srv, err := newV1Server(spec, m.statsFor)
	if err != nil {
		return err
	}
	m.v1Servers[spec.Tag] = srv
	return nil
}

func (m *NodeManager) AddUser(u UserSpec) error {
	m.mu.RLock()
	defer m.mu.RUnlock()
	if u.Version == 2 {
		for _, s := range m.v2Servers {
			if err := s.AddUser(u.Username, u.Key); err != nil {
				return err
			}
		}
		return nil
	}
	for _, s := range m.v1Servers {
		s.AddUser(u.Username, u.Key)
	}
	return nil
}

func (m *NodeManager) RemoveUser(username string) {
	m.mu.RLock()
	defer m.mu.RUnlock()
	for _, s := range m.v1Servers {
		s.RemoveUser(username)
	}
	for _, s := range m.v2Servers {
		_ = s.RemoveUser(username)
	}
}

func (m *NodeManager) CollectStats() map[string]int64 {
	m.mu.RLock()
	defer m.mu.RUnlock()
	out := make(map[string]int64, len(m.stats))
	for u, st := range m.stats {
		out[u] = st.tx.Load() + st.rx.Load()
	}
	return out
}

// ---- v1 server ----

type v1Server struct {
	ln        net.Listener
	protoConf sudoku.ProtocolConfig
	fallback  string
	statsFor  func(string) *userTraffic

	mu      sync.RWMutex
	allowed map[string]string
	active  map[string]map[net.Conn]struct{}
}

func newV1Server(spec InboundSpec, statsFor func(string) *userTraffic) (*v1Server, error) {
	ln, err := net.Listen("tcp", spec.Listen)
	if err != nil {
		return nil, err
	}
	def := sudoku.DefaultConfig()
	tt := spec.TableType
	if tt == "" {
		tt = "prefer_ascii"
	}
	tableType, err := sudoku.NormalizeTableType(tt)
	if err != nil {
		_ = ln.Close()
		return nil, err
	}
	tables, err := sudoku.NewServerTablesWithCustomPatterns(sudoku.ServerAEADSeed(spec.Key), tableType, spec.CustomTable, spec.CustomTables)
	if err != nil {
		_ = ln.Close()
		return nil, err
	}
	aead := spec.AEADMethod
	if aead == "" {
		aead = def.AEADMethod
	}
	pure := def.EnablePureDownlink
	if spec.PureDownlink != nil {
		pure = *spec.PureDownlink
	}
	pad := spec.PaddingRate
	if pad == 0 {
		pad = def.PaddingRate
	}
	cfg := sudoku.ProtocolConfig{
		Key:                     spec.Key,
		AEADMethod:              aead,
		PaddingRate:             pad,
		EnablePureDownlink:      pure,
		HandshakeTimeoutSeconds: 10,
		DisableHTTPMask:         spec.DisableMask,
		HTTPMaskMode:            spec.HTTPMaskMode,
		HTTPMaskPathRoot:        spec.PathRoot,
	}
	if len(tables) == 1 {
		cfg.Table = tables[0]
	} else {
		cfg.Tables = tables
	}
	s := &v1Server{
		ln:        ln,
		protoConf: cfg,
		fallback:  spec.Fallback,
		statsFor:  statsFor,
		allowed:   make(map[string]string),
		active:    make(map[string]map[net.Conn]struct{}),
	}
	go s.acceptLoop()
	return s, nil
}

func (s *v1Server) AddUser(username, splitKey string) {
	h := userHashFromHexKey(splitKey)
	s.mu.Lock()
	s.allowed[h] = username
	s.mu.Unlock()
}

func (s *v1Server) RemoveUser(username string) {
	s.mu.Lock()
	for h, u := range s.allowed {
		if u == username {
			delete(s.allowed, h)
		}
	}
	conns := s.active[username]
	delete(s.active, username)
	s.mu.Unlock()
	for c := range conns {
		_ = c.Close()
	}
}

func (s *v1Server) Close() error { return s.ln.Close() }

func (s *v1Server) acceptLoop() {
	for {
		c, err := s.ln.Accept()
		if err != nil {
			return
		}
		go s.handleConn(c)
	}
}

func (s *v1Server) handleConn(raw net.Conn) {
	cConn, meta, err := sudoku.ServerHandshake(raw, &s.protoConf)
	if err != nil {
		_ = raw.Close()
		return
	}
	s.mu.Lock()
	user, ok := s.allowed[meta.UserHash]
	if !ok {
		s.mu.Unlock()
		_ = cConn.Close()
		return
	}
	if s.active[user] == nil {
		s.active[user] = make(map[net.Conn]struct{})
	}
	s.active[user][cConn] = struct{}{}
	s.mu.Unlock()

	defer func() {
		s.mu.Lock()
		if m := s.active[user]; m != nil {
			delete(m, cConn)
		}
		s.mu.Unlock()
		_ = cConn.Close()
	}()

	sess, err := sudoku.ReadServerSession(cConn, meta)
	if err != nil {
		return
	}
	target, err := net.DialTimeout("tcp", sess.Target, 10*time.Second)
	if err != nil {
		return
	}
	defer target.Close()

	st := s.statsFor(user)
	counted := &countingConn{Conn: sess.Conn, stats: st}
	var wg sync.WaitGroup
	wg.Add(2)
	go func() { defer wg.Done(); _, _ = io.Copy(target, counted) }()
	go func() { defer wg.Done(); _, _ = io.Copy(counted, target) }()
	wg.Wait()
}

// ---- v2 server ----

type v2Server struct {
	ln          net.Listener
	serverPriv  string
	paddingRate float64
	srvPtr      atomic.Pointer[tsudoku.Server]
	statsFor    func(string) *userTraffic

	mu     sync.RWMutex
	users  map[string]string
	active map[string]map[io.Closer]struct{}
}

func newV2Server(spec InboundSpec, statsFor func(string) *userTraffic) (*v2Server, error) {
	ln, err := net.Listen("tcp", spec.Listen)
	if err != nil {
		return nil, err
	}
	s := &v2Server{
		ln:          ln,
		serverPriv:  spec.Key,
		paddingRate: spec.PaddingRate,
		statsFor:    statsFor,
		users:       make(map[string]string),
		active:      make(map[string]map[io.Closer]struct{}),
	}
	if err := s.rebuildLocked(); err != nil {
		_ = ln.Close()
		return nil, err
	}
	go s.acceptLoop()
	return s, nil
}

func (s *v2Server) rebuildLocked() error {
	list := make([]tsudoku.User, 0, len(s.users))
	for name, cred := range s.users {
		list = append(list, tsudoku.User{Credential: cred, Name: name})
	}
	srv, err := tsudoku.NewServer(s.serverPriv, list, s.paddingRate)
	if err != nil {
		return err
	}
	srv.HandleTCP = func(conn net.Conn, addr socks5.Addr, user string) {
		s.handleTCP(conn, addr, user)
	}
	srv.HandleUDP = func(d tsudoku.Datagrams, user string) {
		_ = d.Close()
	}
	s.srvPtr.Store(srv)
	return nil
}

func (s *v2Server) AddUser(username, cred string) error {
	s.mu.Lock()
	defer s.mu.Unlock()
	s.users[username] = cred
	return s.rebuildLocked()
}

func (s *v2Server) RemoveUser(username string) error {
	s.mu.Lock()
	delete(s.users, username)
	err := s.rebuildLocked()
	conns := s.active[username]
	delete(s.active, username)
	s.mu.Unlock()
	for c := range conns {
		_ = c.Close()
	}
	return err
}

func (s *v2Server) Close() error { return s.ln.Close() }

func (s *v2Server) acceptLoop() {
	for {
		c, err := s.ln.Accept()
		if err != nil {
			return
		}
		go s.srvPtr.Load().ServeConn(c)
	}
}

func (s *v2Server) handleTCP(conn net.Conn, addr socks5.Addr, user string) {
	s.mu.Lock()
	if _, ok := s.users[user]; !ok {
		s.mu.Unlock()
		_ = conn.Close()
		return
	}
	if s.active[user] == nil {
		s.active[user] = make(map[io.Closer]struct{})
	}
	s.active[user][conn] = struct{}{}
	s.mu.Unlock()

	defer func() {
		s.mu.Lock()
		if m := s.active[user]; m != nil {
			delete(m, conn)
		}
		s.mu.Unlock()
		_ = conn.Close()
	}()

	target, err := net.DialTimeout("tcp", addr.String(), 10*time.Second)
	if err != nil {
		return
	}
	defer target.Close()

	st := s.statsFor(user)
	counted := &countingConn{Conn: conn, stats: st}
	var wg sync.WaitGroup
	wg.Add(2)
	go func() { defer wg.Done(); _, _ = io.Copy(target, counted) }()
	go func() { defer wg.Done(); _, _ = io.Copy(counted, target) }()
	wg.Wait()
}

func main() {
	listenAddr := flag.String("control", "127.0.0.1:19090", "Control API listen address")
	flag.Parse()

	mgr := NewNodeManager()
	mux := http.NewServeMux()

	mux.HandleFunc("/health", func(w http.ResponseWriter, r *http.Request) {
		_ = json.NewEncoder(w).Encode(map[string]any{"ok": true})
	})

	mux.HandleFunc("/inbounds", func(w http.ResponseWriter, r *http.Request) {
		if r.Method != http.MethodPost {
			http.Error(w, "method not allowed", http.StatusMethodNotAllowed)
			return
		}
		var spec InboundSpec
		if err := json.NewDecoder(r.Body).Decode(&spec); err != nil {
			http.Error(w, err.Error(), http.StatusBadRequest)
			return
		}
		if err := mgr.StartInbound(spec); err != nil {
			http.Error(w, err.Error(), http.StatusInternalServerError)
			return
		}
		_ = json.NewEncoder(w).Encode(map[string]any{"ok": true})
	})

	mux.HandleFunc("/users/add", func(w http.ResponseWriter, r *http.Request) {
		if r.Method != http.MethodPost {
			http.Error(w, "method not allowed", http.StatusMethodNotAllowed)
			return
		}
		var u UserSpec
		if err := json.NewDecoder(r.Body).Decode(&u); err != nil {
			http.Error(w, err.Error(), http.StatusBadRequest)
			return
		}
		if err := mgr.AddUser(u); err != nil {
			http.Error(w, err.Error(), http.StatusBadRequest)
			return
		}
		_ = json.NewEncoder(w).Encode(map[string]any{"ok": true})
	})

	mux.HandleFunc("/users/remove", func(w http.ResponseWriter, r *http.Request) {
		if r.Method != http.MethodPost {
			http.Error(w, "method not allowed", http.StatusMethodNotAllowed)
			return
		}
		var body struct {
			Username string `json:"username"`
		}
		if err := json.NewDecoder(r.Body).Decode(&body); err != nil {
			http.Error(w, err.Error(), http.StatusBadRequest)
			return
		}
		mgr.RemoveUser(body.Username)
		_ = json.NewEncoder(w).Encode(map[string]any{"ok": true})
	})

	mux.HandleFunc("/stats", func(w http.ResponseWriter, r *http.Request) {
		_ = json.NewEncoder(w).Encode(mgr.CollectStats())
	})

	mux.HandleFunc("/keygen", func(w http.ResponseWriter, r *http.Request) {
		ver := r.URL.Query().Get("version")
		if ver == "2" {
			priv, pub := session.GenerateKey()
			upriv, _ := session.GenerateKey()
			cred, _ := session.Credential(upriv)
			_ = json.NewEncoder(w).Encode(map[string]string{
				"server_private": priv,
				"server_public":  pub,
				"user_private":   upriv,
				"credential":     cred,
			})
			return
		}
		kp, err := sudokucrypto.GenerateMasterKey()
		if err != nil {
			http.Error(w, err.Error(), http.StatusInternalServerError)
			return
		}
		split, err := sudokucrypto.SplitPrivateKey(kp.Private)
		if err != nil {
			http.Error(w, err.Error(), http.StatusInternalServerError)
			return
		}
		_ = json.NewEncoder(w).Encode(map[string]string{
			"server_private": hex.EncodeToString(kp.Private.Bytes()),
			"server_public":  hex.EncodeToString(kp.Public.Bytes()),
			"split_key":      split,
		})
	})

	srv := &http.Server{Addr: *listenAddr, Handler: mux}
	go func() {
		sig := make(chan os.Signal, 1)
		signal.Notify(sig, syscall.SIGINT, syscall.SIGTERM)
		<-sig
		_ = srv.Close()
	}()

	log.Printf("sudoku-node control listening on %s", *listenAddr)
	if err := srv.ListenAndServe(); err != nil && err != http.ErrServerClosed {
		fmt.Fprintf(os.Stderr, "sudoku-node error: %v\n", err)
		os.Exit(1)
	}
}
