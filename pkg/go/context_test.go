package event

import (
	"reflect"
	"runtime"
	"testing"

	"github.com/veynu/veynu/pkg/go"
)

func TestChildFirst(t *testing.T) {
	for _, name := range []string{"live", "dropped"} {
		t.Run(name, func(t *testing.T) {
			root := veynu.New()
			defer runtime.KeepAlive(root)
			child := must(root.Child())
			e := New()
			var trace string
			must(e.On[int](child, func(int) { trace += "c" }))
			parent := e
			must(parent.On[int](root, func(int) { trace += "p" }))
			parent.Emit(0)
			check(t, child.Dispose(), nil)
			if name == "dropped" {
				parent = nil
				runtime.GC()
			}
			must(e.On[int](root, func(int) { trace += "f" }))
			e.Emit(1)
			if parent != nil {
				parent.Emit(2)
			} else {
				e.Emit(2)
			}
			if trace != "cppfpf" {
				t.Fatal(trace)
			}
		})
	}
}

func TestSiblingLifetimes(t *testing.T) {
	root := veynu.New()
	a, b := must(root.Child()), must(root.Child())
	e := New()
	var trace string
	must(e.On[int](a, func(int) { trace += "a" }))
	must(e.On[int](b, func(int) { trace += "b" }))
	must(e.On[int](root, func(int) { trace += "p" }))
	e.Emit(0)
	check(t, a.Dispose(), nil)
	e.Emit(0)
	inactive := func(ctx veynu.Context) {
		_, err := e.On[*int](ctx, increment)
		check(t, err, veynu.ErrContextInactive)
	}
	inactive(a)
	check(t, root.Dispose(), nil)
	inactive(root)
	inactive(b)
	e.Emit(0)
	if trace != "abpbp" {
		t.Fatal(trace)
	}
}

func TestScopes(t *testing.T) {
	root := veynu.New()
	early := must(root.Fork())
	shared, separate := New(), New()
	other := veynu.New()
	link := must(other.Join(root))
	contexts := []veynu.Context{root, must(root.Fork()), must(root.Isolate()), early, other}
	defer runtime.KeepAlive(contexts)
	var trace string
	for i, ctx := range contexts {
		must(shared.On[int](ctx, func(int) { trace += "pfibj"[i : i+1] }))
	}
	must(separate.On[int](root, func(int) { trace += "s" }))
	shared.Emit(0)
	separate.Emit(0)
	check(t, link.Dispose(), nil)
	shared.Emit(0)
	if trace != "pfibjspfibj" {
		t.Fatal(trace)
	}
}

func TestTransientParticipation(t *testing.T) {
	for _, name := range []string{"parent", "fork"} {
		t.Run(name, func(t *testing.T) {
			root := veynu.New()
			defer runtime.KeepAlive(root)
			child := must(root.Child())
			fork := must(root.Fork())
			defer runtime.KeepAlive(fork)
			owner := root
			if name == "fork" {
				owner = fork
			}
			e := New()
			var trace string
			must(e.On[int](owner, func(n int) {
				trace += "a"
				if n == 0 {
					check(t, child.Dispose(), nil)
					runtime.GC()
					e.Emit(1)
				}
			}))
			must(e.On[int](child, func(int) { trace += "c" }))
			e.Emit(0)
			if trace != "aac" {
				t.Fatal(trace)
			}
		})
	}
}

func TestDroppedListeners(t *testing.T) {
	for _, mixed := range []bool{false, true} {
		root := veynu.New()
		b := New()
		var trace string
		var first veynu.Disposable
		if mixed {
			first = must(b.On[int](root, func(int) { trace += "a" }))
		}
		dropped := func() veynu.WeakContext {
			plugin := veynu.New()
			check(t, plugin.Extend(root), nil)

			for range 256 {
				must(b.On[int](plugin, func(int) { trace += "x" }))
			}
			return plugin.Downgrade()
		}()
		if mixed {
			must(b.On[int](root, func(int) { trace += "b" }))
		}
		for range 5 {
			runtime.GC()
			if _, ok := dropped.Upgrade(); !ok {
				break
			}
		}
		runtime.GC()
		b.Emit(0)
		entries, ok := b.listeners[reflect.TypeFor[int]()].([]entry[int])
		if mixed {
			if len(entries) != 2 || cap(entries) > 8 {
				t.Fatalf("retained %d/%d", len(entries), cap(entries))
			}
			check(t, first.Dispose(), nil)
			b.Emit(0)
			if trace != "abb" {
				t.Fatal(trace)
			}
		} else if ok || trace != "" {
			t.Errorf("empty bucket retained %d listeners, trace %q", len(entries), trace)
		}
		runtime.KeepAlive(root)
	}
}

func TestJoinBeforeSubscriptions(t *testing.T) {
	receiver, target := veynu.New(), veynu.New()
	defer runtime.KeepAlive(receiver)
	defer runtime.KeepAlive(target)
	link := must(receiver.Join(target))
	local, remote := New(), New()
	var trace string
	must(local.On[int](receiver, func(int) { trace += "l" }))
	must(remote.On[int](target, func(int) { trace += "r" }))
	local.Emit(0)
	remote.Emit(0)
	must(remote.On[int](receiver, func(int) { trace += "s" }))
	check(t, link.Dispose(), nil)
	check(t, receiver.Extend(target), nil)
	local.Emit(0)
	remote.Emit(0)
	if trace != "lrlrs" {
		t.Fatal(trace)
	}
}

func TestSubscriptionLifetimes(t *testing.T) {
	root := veynu.New()
	defer runtime.KeepAlive(root)
	e := New()
	child := must(root.Child())
	var calls int
	for range 32 {
		must(e.On[*int](root, increment))
		must(e.On[*int](child, increment))
	}
	e.Emit(&calls)
	if calls != 64 {
		t.Fatal(calls)
	}
	check(t, child.Dispose(), nil)
	for range 64 {
		plugin := veynu.New()
		check(t, plugin.Extend(root), nil)
		must(e.On[*int](plugin, increment))
	}
	for range 20 {
		runtime.GC()
		runtime.Gosched()
		calls = 0
		e.Emit(&calls)
		if calls == 32 {
			return
		}
	}
	t.Fatalf("after GC got %d calls", calls)
}
