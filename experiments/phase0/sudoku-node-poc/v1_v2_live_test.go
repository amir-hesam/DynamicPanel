package main

import (
	"bytes"
	"context"
	"crypto/sha256"
	"encoding/hex"
	"errors"
	"io"
	"net"
	"sync"
	"sync/atomic"
	"testing"
	"time"

	"github.com/metacubex/mihomo/transport/socks5"
	"github.com/metacubex/mihomo/transport/sudoku"
	sudokucrypto "github.com/metacubex/mihomo/transport/sudoku/crypto"
	"github.com/metacubex/mihomo/transport/sudoku/tsudoku"
	"github.com/metacubex/mihomo/transport/sudoku/tsudoku/session"
)

type userTraffic struct {
	tx atomic.Int64 // bytes written to client (downlink)
	rx atomic.Int64 // bytes read from client (uplink)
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
	b, err := hex.DecodeString(keyHex)
	if err != nil {
		return ""
	}
	sum := sha256.Sum256(b)
	return hex.EncodeToString(sum[:8])
}

// startEchoServer starts a local TCP echo server and returns its address.
func startEchoServer(t *testing.T) string {
	t.Helper()
	ln, err := net.Listen("tcp", "127.0.0.1:0")
	if err != nil {
		t.Fatalf("echo listen: %v", err)
	}
	t.Cleanup(func() { _ = ln.Close() })
	go func() {
		for {
			c, err := ln.Accept()
			if err != nil {
				return
			}
			go func(conn net.Conn) {
				defer conn.Close()
				_, _ = io.Copy(conn, conn)
			}(c)
		}
	}()
	return ln.Addr().String()
}

// ---- Sudoku v1 Live Wrapper ----

type v1LiveServer struct {
	ln        net.Listener
	protoConf sudoku.ProtocolConfig

	mu      sync.RWMutex
	allowed map[string]string // userHash -> username
	active  map[string]map[net.Conn]struct{}
	stats   map[string]*userTraffic
}

func newV1LiveServer(masterPubKey string) (*v1LiveServer, error) {
	ln, err := net.Listen("tcp", "127.0.0.1:0")
	if err != nil {
		return nil, err
	}
	def := sudoku.DefaultConfig()
	tables, err := sudoku.NewServerTablesWithCustomPatterns(sudoku.ServerAEADSeed(masterPubKey), "prefer_ascii", "", nil)
	if err != nil {
		_ = ln.Close()
		return nil, err
	}
	cfg := sudoku.ProtocolConfig{
		Key:                     masterPubKey,
		AEADMethod:              def.AEADMethod,
		PaddingRate:             def.PaddingRate,
		EnablePureDownlink:      def.EnablePureDownlink,
		HandshakeTimeoutSeconds: 5,
		DisableHTTPMask:         true,
		Table:                   tables[0],
	}
	s := &v1LiveServer{
		ln:        ln,
		protoConf: cfg,
		allowed:   make(map[string]string),
		active:    make(map[string]map[net.Conn]struct{}),
		stats:     make(map[string]*userTraffic),
	}
	go s.acceptLoop()
	return s, nil
}

func (s *v1LiveServer) AddUser(name, splitKey string) {
	h := userHashFromHexKey(splitKey)
	s.mu.Lock()
	defer s.mu.Unlock()
	s.allowed[h] = name
	if _, ok := s.stats[name]; !ok {
		s.stats[name] = &userTraffic{}
	}
}

func (s *v1LiveServer) RemoveUser(name string) {
	s.mu.Lock()
	for h, u := range s.allowed {
		if u == name {
			delete(s.allowed, h)
		}
	}
	conns := s.active[name]
	delete(s.active, name)
	s.mu.Unlock()

	for c := range conns {
		_ = c.Close()
	}
}

func (s *v1LiveServer) Stats(name string) (tx, rx int64) {
	s.mu.RLock()
	st := s.stats[name]
	s.mu.RUnlock()
	if st == nil {
		return 0, 0
	}
	return st.tx.Load(), st.rx.Load()
}

func (s *v1LiveServer) Close() error { return s.ln.Close() }

func (s *v1LiveServer) acceptLoop() {
	for {
		c, err := s.ln.Accept()
		if err != nil {
			return
		}
		go s.handleConn(c)
	}
}

func (s *v1LiveServer) handleConn(raw net.Conn) {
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
	st := s.stats[user]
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
	target, err := net.Dial("tcp", sess.Target)
	if err != nil {
		return
	}
	defer target.Close()

	counted := &countingConn{Conn: sess.Conn, stats: st}
	var wg sync.WaitGroup
	wg.Add(2)
	go func() {
		defer wg.Done()
		_, _ = io.Copy(target, counted)
	}()
	go func() {
		defer wg.Done()
		_, _ = io.Copy(counted, target)
	}()
	wg.Wait()
}

func dialSudokuV1(t *testing.T, serverAddr, userKey, targetAddr string) net.Conn {
	t.Helper()
	raw, err := net.Dial("tcp", serverAddr)
	if err != nil {
		t.Fatalf("dial v1: %v", err)
	}
	def := sudoku.DefaultConfig()
	tables, err := sudoku.NewClientTablesWithCustomPatterns(sudoku.ClientAEADSeed(userKey), "prefer_ascii", "", nil)
	if err != nil {
		_ = raw.Close()
		t.Fatalf("v1 client tables: %v", err)
	}
	cfg := sudoku.ProtocolConfig{
		Key:                     userKey,
		TargetAddress:           targetAddr,
		AEADMethod:              def.AEADMethod,
		PaddingRate:             def.PaddingRate,
		EnablePureDownlink:      def.EnablePureDownlink,
		HandshakeTimeoutSeconds: 5,
		DisableHTTPMask:         true,
		Table:                   tables[0],
	}
	c, err := sudoku.ClientHandshake(raw, &cfg)
	if err != nil {
		_ = raw.Close()
		t.Fatalf("v1 client handshake: %v", err)
	}
	addrBuf, err := sudoku.EncodeAddress(targetAddr)
	if err != nil {
		_ = c.Close()
		t.Fatalf("v1 encode target: %v", err)
	}
	if err := sudoku.WriteKIPMessage(c, sudoku.KIPTypeOpenTCP, addrBuf); err != nil {
		_ = c.Close()
		t.Fatalf("v1 open tcp: %v", err)
	}
	return c
}

func TestSudokuV1LiveAddRemoveAndTraffic(t *testing.T) {
	kp, err := sudokucrypto.GenerateMasterKey()
	if err != nil {
		t.Fatalf("gen master key: %v", err)
	}
	masterPub := hex.EncodeToString(kp.Public.Bytes())
	keyA, _ := sudokucrypto.SplitPrivateKey(kp.Private)
	keyB, _ := sudokucrypto.SplitPrivateKey(kp.Private)
	keyC, _ := sudokucrypto.SplitPrivateKey(kp.Private)

	echoAddr := startEchoServer(t)
	srv, err := newV1LiveServer(masterPub)
	if err != nil {
		t.Fatalf("newV1LiveServer: %v", err)
	}
	defer srv.Close()

	srv.AddUser("userA", keyA)
	srv.AddUser("userB", keyB)

	connA := dialSudokuV1(t, srv.ln.Addr().String(), keyA, echoAddr)
	defer connA.Close()
	connB := dialSudokuV1(t, srv.ln.Addr().String(), keyB, echoAddr)
	defer connB.Close()

	msgA := []byte("hello-from-A-v1!")
	if _, err := connA.Write(msgA); err != nil {
		t.Fatalf("write A: %v", err)
	}
	bufA := make([]byte, len(msgA))
	if _, err := io.ReadFull(connA, bufA); err != nil || !bytes.Equal(bufA, msgA) {
		t.Fatalf("read A: %v %q", err, bufA)
	}

	// Add userC live without restarting listener
	srv.AddUser("userC", keyC)
	connC := dialSudokuV1(t, srv.ln.Addr().String(), keyC, echoAddr)
	defer connC.Close()
	msgC := []byte("live-added-C-v1")
	if _, err := connC.Write(msgC); err != nil {
		t.Fatalf("write C: %v", err)
	}
	bufC := make([]byte, len(msgC))
	if _, err := io.ReadFull(connC, bufC); err != nil || !bytes.Equal(bufC, msgC) {
		t.Fatalf("read C: %v %q", err, bufC)
	}

	// Remove userA live: active connA must close, connB must remain alive
	srv.RemoveUser("userA")
	_ = connA.SetReadDeadline(time.Now().Add(500 * time.Millisecond))
	one := make([]byte, 1)
	if _, err := connA.Read(one); err == nil {
		t.Fatalf("expected userA active connection to be closed after RemoveUser")
	}

	// Verify userB still works uninterrupted
	msgB := []byte("still-alive-B-v1!")
	if _, err := connB.Write(msgB); err != nil {
		t.Fatalf("write B: %v", err)
	}
	bufB := make([]byte, len(msgB))
	if _, err := io.ReadFull(connB, bufB); err != nil || !bytes.Equal(bufB, msgB) {
		t.Fatalf("read B: %v %q", err, bufB)
	}

	// Verify per-user traffic counters
	txA, rxA := srv.Stats("userA")
	txB, rxB := srv.Stats("userB")
	txC, rxC := srv.Stats("userC")
	if rxA != int64(len(msgA)) || txA != int64(len(msgA)) {
		t.Fatalf("userA traffic mismatch: got tx=%d rx=%d want %d", txA, rxA, len(msgA))
	}
	if rxB != int64(len(msgB)) || txB != int64(len(msgB)) {
		t.Fatalf("userB traffic mismatch: got tx=%d rx=%d want %d", txB, rxB, len(msgB))
	}
	if rxC != int64(len(msgC)) || txC != int64(len(msgC)) {
		t.Fatalf("userC traffic mismatch: got tx=%d rx=%d want %d", txC, rxC, len(msgC))
	}
}

// ---- Sudoku v2 (tsudoku) Live Wrapper ----

type v2LiveServer struct {
	ln          net.Listener
	serverPriv  string
	paddingRate float64
	srvPtr      atomic.Pointer[tsudoku.Server]

	mu     sync.RWMutex
	users  map[string]string // name -> credential
	active map[string]map[io.Closer]struct{}
	stats  map[string]*userTraffic
}

func newV2LiveServer(serverPriv string, paddingRate float64) (*v2LiveServer, error) {
	ln, err := net.Listen("tcp", "127.0.0.1:0")
	if err != nil {
		return nil, err
	}
	s := &v2LiveServer{
		ln:          ln,
		serverPriv:  serverPriv,
		paddingRate: paddingRate,
		users:       make(map[string]string),
		active:      make(map[string]map[io.Closer]struct{}),
		stats:       make(map[string]*userTraffic),
	}
	if err := s.rebuildLocked(); err != nil {
		_ = ln.Close()
		return nil, err
	}
	go s.acceptLoop()
	return s, nil
}

func (s *v2LiveServer) rebuildLocked() error {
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

func (s *v2LiveServer) AddUser(name, cred string) error {
	s.mu.Lock()
	defer s.mu.Unlock()
	s.users[name] = cred
	if _, ok := s.stats[name]; !ok {
		s.stats[name] = &userTraffic{}
	}
	return s.rebuildLocked()
}

func (s *v2LiveServer) RemoveUser(name string) error {
	s.mu.Lock()
	delete(s.users, name)
	err := s.rebuildLocked()
	conns := s.active[name]
	delete(s.active, name)
	s.mu.Unlock()

	for c := range conns {
		_ = c.Close()
	}
	return err
}

func (s *v2LiveServer) Stats(name string) (tx, rx int64) {
	s.mu.RLock()
	st := s.stats[name]
	s.mu.RUnlock()
	if st == nil {
		return 0, 0
	}
	return st.tx.Load(), st.rx.Load()
}

func (s *v2LiveServer) Close() error { return s.ln.Close() }

func (s *v2LiveServer) acceptLoop() {
	for {
		c, err := s.ln.Accept()
		if err != nil {
			return
		}
		srv := s.srvPtr.Load()
		go srv.ServeConn(c)
	}
}

func (s *v2LiveServer) handleTCP(conn net.Conn, addr socks5.Addr, user string) {
	s.mu.Lock()
	if _, ok := s.users[user]; !ok {
		s.mu.Unlock()
		_ = conn.Close()
		return
	}
	st := s.stats[user]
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

	target, err := net.Dial("tcp", addr.String())
	if err != nil {
		return
	}
	defer target.Close()

	counted := &countingConn{Conn: conn, stats: st}
	var wg sync.WaitGroup
	wg.Add(2)
	go func() {
		defer wg.Done()
		_, _ = io.Copy(target, counted)
	}()
	go func() {
		defer wg.Done()
		_, _ = io.Copy(counted, target)
	}()
	wg.Wait()
}

func newV2Client(t *testing.T, serverAddr, serverPub, userPriv string) *tsudoku.Client {
	t.Helper()
	hs, err := session.NewClient(serverPub, userPriv, 0.1)
	if err != nil {
		t.Fatalf("session.NewClient: %v", err)
	}
	cl := tsudoku.NewClient(hs, 1)
	cl.Dial = func(ctx context.Context) (net.Conn, error) {
		return (&net.Dialer{}).DialContext(ctx, "tcp", serverAddr)
	}
	return cl
}

func TestSudokuV2LiveAddRemoveAndTraffic(t *testing.T) {
	serverPriv, serverPub := session.GenerateKey()
	privA, _ := session.GenerateKey()
	credA, _ := session.Credential(privA)
	privB, _ := session.GenerateKey()
	credB, _ := session.Credential(privB)
	privC, _ := session.GenerateKey()
	credC, _ := session.Credential(privC)

	echoAddr := startEchoServer(t)
	targetSocks := socks5.ParseAddr(echoAddr)
	if targetSocks == nil {
		t.Fatalf("parse echo addr")
	}

	srv, err := newV2LiveServer(serverPriv, 0.1)
	if err != nil {
		t.Fatalf("newV2LiveServer: %v", err)
	}
	defer srv.Close()

	if err := srv.AddUser("userA", credA); err != nil {
		t.Fatalf("add userA: %v", err)
	}
	if err := srv.AddUser("userB", credB); err != nil {
		t.Fatalf("add userB: %v", err)
	}

	clA := newV2Client(t, srv.ln.Addr().String(), serverPub, privA)
	defer clA.Close()
	clB := newV2Client(t, srv.ln.Addr().String(), serverPub, privB)
	defer clB.Close()

	ctx := context.Background()
	streamA, err := clA.DialTCP(ctx, targetSocks)
	if err != nil {
		t.Fatalf("dial A: %v", err)
	}
	defer streamA.Close()

	streamB, err := clB.DialTCP(ctx, targetSocks)
	if err != nil {
		t.Fatalf("dial B: %v", err)
	}
	defer streamB.Close()

	msgA := []byte("hello-from-A-v2!")
	if _, err := streamA.Write(msgA); err != nil {
		t.Fatalf("write A: %v", err)
	}
	bufA := make([]byte, len(msgA))
	if _, err := io.ReadFull(streamA, bufA); err != nil || !bytes.Equal(bufA, msgA) {
		t.Fatalf("read A: %v %q", err, bufA)
	}

	// Add userC live without restarting listener
	if err := srv.AddUser("userC", credC); err != nil {
		t.Fatalf("add userC: %v", err)
	}
	clC := newV2Client(t, srv.ln.Addr().String(), serverPub, privC)
	defer clC.Close()
	streamC, err := clC.DialTCP(ctx, targetSocks)
	if err != nil {
		t.Fatalf("dial C: %v", err)
	}
	defer streamC.Close()
	msgC := []byte("live-added-C-v2")
	if _, err := streamC.Write(msgC); err != nil {
		t.Fatalf("write C: %v", err)
	}
	bufC := make([]byte, len(msgC))
	if _, err := io.ReadFull(streamC, bufC); err != nil || !bytes.Equal(bufC, msgC) {
		t.Fatalf("read C: %v %q", err, bufC)
	}

	// Remove userA live: active streamA must close, streamB must keep working, new userA dial must fail
	if err := srv.RemoveUser("userA"); err != nil {
		t.Fatalf("remove userA: %v", err)
	}
	_ = streamA.SetReadDeadline(time.Now().Add(500 * time.Millisecond))
	one := make([]byte, 1)
	if _, err := streamA.Read(one); err == nil || errors.Is(err, context.DeadlineExceeded) {
		t.Fatalf("expected userA active stream to be closed after RemoveUser")
	}

	// New connection from removed userA must fail
	clA2 := newV2Client(t, srv.ln.Addr().String(), serverPub, privA)
	defer clA2.Close()
	dialCtx, cancel := context.WithTimeout(ctx, 500*time.Millisecond)
	defer cancel()
	if s2, err := clA2.DialTCP(dialCtx, targetSocks); err == nil {
		// tsudoku uses 0-RTT client hello; DialTCP returns before server handshake rejection arrives.
		// Writing and reading must fail immediately when the server rejects the removed user.
		_, _ = s2.Write([]byte("ping"))
		_ = s2.SetReadDeadline(time.Now().Add(500 * time.Millisecond))
		b := make([]byte, 1)
		if _, rerr := s2.Read(b); rerr == nil {
			_ = s2.Close()
			t.Fatalf("expected removed userA stream to fail on Read")
		}
		_ = s2.Close()
	}

	// Verify userB still works uninterrupted
	msgB := []byte("still-alive-B-v2!")
	if _, err := streamB.Write(msgB); err != nil {
		t.Fatalf("write B: %v", err)
	}
	bufB := make([]byte, len(msgB))
	if _, err := io.ReadFull(streamB, bufB); err != nil || !bytes.Equal(bufB, msgB) {
		t.Fatalf("read B: %v %q", err, bufB)
	}

	// Verify per-user traffic counters
	txA, rxA := srv.Stats("userA")
	txB, rxB := srv.Stats("userB")
	txC, rxC := srv.Stats("userC")
	if rxA != int64(len(msgA)) || txA != int64(len(msgA)) {
		t.Fatalf("userA traffic mismatch: got tx=%d rx=%d want %d", txA, rxA, len(msgA))
	}
	if rxB != int64(len(msgB)) || txB != int64(len(msgB)) {
		t.Fatalf("userB traffic mismatch: got tx=%d rx=%d want %d", txB, rxB, len(msgB))
	}
	if rxC != int64(len(msgC)) || txC != int64(len(msgC)) {
		t.Fatalf("userC traffic mismatch: got tx=%d rx=%d want %d", txC, rxC, len(msgC))
	}
}
