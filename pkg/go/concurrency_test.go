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
	ctx := veynu.New()
	defer runtime.KeepAlive(ctx)
	b := New()
	var trace string
	var old veynu.Disposable
	must(b.On[int](ctx, func(n int) {
		trace += "a"
		if n == 0 {
			if err := old.Dispose(); err != nil {
				panic(err)
			}
			must(b.On[int](ctx, func(int) { trace += "c" }))
			b.Emit(1)
		}
	}))
	old = must(b.On[int](ctx, func(int) { trace += "b" }))
	concurrent(t, 1, func(int) error { b.Emit(0); return nil })
	if trace != "aacb" {
		t.Fatal(trace)
	}
}

func TestConcurrentEmitter(t *testing.T) {
	ctx := veynu.New()
	defer runtime.KeepAlive(ctx)
	var b Emitter
	const n = 16
	var calls atomic.Int64
	handler := func(int) { calls.Add(1) }
	var registrations [n]veynu.Disposable
	concurrent(t, n, func(i int) error {
		var err error
		registrations[i], err = b.On[int](ctx, handler)
		return err
	})

	concurrent(t, n, func(i int) error { b.Emit(i); return nil })
	if got := calls.Swap(0); got != n*n {
		t.Fatal(got)
	}
	var stable, added atomic.Int64
	must(b.On[int](ctx, func(int) { stable.Add(1) }))
	concurrent(t, 3*n, func(i int) error {
		switch i / n {
		case 0:
			return registrations[i].Dispose()
		case 1:
			b.Emit(i)
			return nil
		default:
			_, err := b.On[int](ctx, func(int) { added.Add(1) })
			return err
		}
	})
	if old, newCount := calls.Swap(0), added.Swap(0); old > n*n || newCount > n*n || stable.Load() != n {
		t.Fatalf("old=%d added=%d stable=%d", old, newCount, stable.Load())
	}
	b.Emit(0)
	if calls.Load() != 0 || added.Load() != n {
		t.Fatalf("old=%d added=%d", calls.Load(), added.Load())
	}
}

func TestOnceNestedSnapshot(t *testing.T) {
	ctx := veynu.New()
	defer runtime.KeepAlive(ctx)
	b := New()
	var trace string

	must(b.On[int](ctx, func(n int) {
		trace += "a"
		if n == 0 {
			b.Emit(1)
		}
	}))
	must(b.On[int](ctx, Action(func(n int) {
		trace += "h"
		if n == 1 {
			b.Emit(2)
		}
	}).Once().Filter(func(int) bool { trace += "f"; return true })))
	must(b.On[int](ctx, func(int) { trace += "b" }))
	concurrent(t, 1, func(int) error { b.Emit(0); return nil })
	if trace != "aafhabbb" {
		t.Fatal(trace)
	}
}

func TestOnceConcurrent(t *testing.T) {
	const count = 8
	ctx := veynu.New()
	defer runtime.KeepAlive(ctx)
	b := New()
	var entered, handled, normal atomic.Int32
	ready := make(chan struct{})
	d := must(b.On[int](ctx, Action(func(int) { handled.Add(1) }).Once().Filter(func(int) bool {
		if entered.Add(1) == count {
			close(ready)
		}
		select {
		case <-ready:
			return true
		case <-time.After(3 * time.Second):
			t.Error("predicate timeout")
			return false
		}
	})))
	must(b.On[int](ctx, func(int) { normal.Add(1) }))
	concurrent(t, count, func(n int) error { b.Emit(n); return nil })
	if entered.Load() != count || handled.Load() != 1 || normal.Load() != count || !d.IsDisposed() {
		t.Fatalf("entered=%d handled=%d normal=%d disposed=%v", entered.Load(), handled.Load(), normal.Load(), d.IsDisposed())
	}
}

func TestFlowNested(t *testing.T) {
	ctx := veynu.New()
	defer runtime.KeepAlive(ctx)
	b := New()
	var trace string
	must(b.On[int](ctx, func(n int) Flow {
		trace += "a"
		if n == 1 {
			return Stop
		}
		if n == 0 {
			b.Emit(1)
		}
		return Continue
	}))
	must(b.On[int](ctx, func(int) { trace += "b" }))
	concurrent(t, 1, func(int) error { b.Emit(0); return nil })
	b.Emit(2)
	if trace != "aabab" {
		t.Fatal(trace)
	}
}

func TestFlowConcurrent(t *testing.T) {
	ctx := veynu.New()
	defer runtime.KeepAlive(ctx)
	b := New()
	const count = 8
	var entered atomic.Int32
	var calls [count]atomic.Int32
	ready := make(chan struct{})
	stopped := make(chan struct{})
	abort := make(chan struct{})
	defer close(abort)
	must(b.On[int](ctx, func(i int) Flow {
		if entered.Add(1) == count {
			close(ready)
		}
		if i == 0 {
			select {
			case <-ready:
			case <-abort:
			}
			return Stop
		}
		select {
		case <-stopped:
		case <-abort:
		}
		return Continue
	}))
	must(b.On[int](ctx, func(i int) { calls[i].Add(1) }))
	concurrent(t, count, func(i int) error {
		if i == 0 {
			defer close(stopped)
		}
		b.Emit(i)
		return nil
	})
	for i := range calls {
		want := int32(1)
		if i == 0 {
			want = 0
		}
		if got := calls[i].Load(); got != want {
			t.Fatalf("event %d got %d calls, want %d", i, got, want)
		}
	}
}
