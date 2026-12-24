package event

import (
	"runtime"
	"sync/atomic"
	"testing"
	"time"

	"github.com/veynu/veynu/pkg/go"
)

func concurrent(t *testing.T, n int, run func(int) error) {
	t.Helper()
	start := make(chan struct{})
	done := make(chan error, n)
	for i := range n {
		go func() { <-start; done <- run(i) }()
	}
	close(start)
	timeout := time.After(5 * time.Second)
	for range n {
		select {
		case err := <-done:
			check(t, err, nil)
		case <-timeout:
			t.Fatal("timeout")
		}
	}
}

func TestNestedSnapshot(t *testing.T) {
	b := must(New(veynu.New()))
	var trace string
	var old veynu.Disposable
	must(b.On[int](func(n int) {
		trace += "a"
		if n == 0 {
			if err := old.Dispose(); err != nil {
				panic(err)
			}
			must(b.On[int](func(int) { trace += "c" }))
			if err := b.Emit(1); err != nil {
				panic(err)
			}
		}
	}))
	old = must(b.On[int](func(int) { trace += "b" }))
	concurrent(t, 1, func(int) error { return b.Emit(0) })
	if trace != "aacb" {
		t.Fatal(trace)
	}
}

func TestConcurrentBus(t *testing.T) {
	root := veynu.New()
	defer runtime.KeepAlive(root)
	const n = 16
	var calls atomic.Int64
	handler := func(int) { calls.Add(1) }
	var registrations [n]veynu.Disposable
	concurrent(t, n, func(i int) error {
		b, err := New(root)
		if err != nil {
			return err
		}
		registrations[i], err = b.On[int](handler)
		return err
	})
	b := must(New(root))
	concurrent(t, n, func(i int) error { return b.Emit(i) })
	if got := calls.Swap(0); got != n*n {
		t.Fatal(got)
	}
	var stable, added atomic.Int64
	must(b.On[int](func(int) { stable.Add(1) }))
	concurrent(t, 3*n, func(i int) error {
		switch i / n {
		case 0:
			return registrations[i].Dispose()
		case 1:
			return b.Emit(i)
		default:
			_, err := b.On[int](func(int) { added.Add(1) })
			return err
		}
	})
	if old, newCount := calls.Swap(0), added.Swap(0); old > n*n || newCount > n*n || stable.Load() != n {
		t.Fatalf("old=%d added=%d stable=%d", old, newCount, stable.Load())
	}
	check(t, b.Emit(0), nil)
	if calls.Load() != 0 || added.Load() != n {
		t.Fatalf("old=%d added=%d", calls.Load(), added.Load())
	}
}
