package main

import (
	"testing"
)

func TestNodeManagerLifecycle(t *testing.T) {
	mgr := NewNodeManager()
	st := mgr.statsFor("alice")
	st.tx.Add(1024)
	st.rx.Add(2048)

	stats := mgr.CollectStats()
	if stats["alice"] != 3072 {
		t.Fatalf("expected 3072 bytes, got %d", stats["alice"])
	}
}
