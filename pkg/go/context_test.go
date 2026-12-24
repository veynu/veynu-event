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
			var trace string
			must(must(New(child)).On[int](func(int) { trace += "c" }))
			parent := must(New(root))
			must(parent.On[int](func(int) { trace += "p" }))
			check(t, parent.Emit(0), nil)
			check(t, child.Dispose(), nil)
			if name == "dropped" {
				parent = Bus{}
				runtime.GC()
			}
			fresh := must(New(root))
			must(fresh.On[int](func(int) { trace += "f" }))
			check(t, fresh.Emit(1), nil)
			if name == "live" {
				check(t, parent.Emit(2), nil)
			} else {
				check(t, must(New(root)).Emit(2), nil)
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
	left, right := must(New(a)), must(New(b))
	parent := must(New(root))
	var trace string
	must(left.On[int](func(int) { trace += "a" }))
	must(right.On[int](func(int) { trace += "b" }))
	must(parent.On[int](func(int) { trace += "p" }))
	check(t, right.Emit(0), nil)
	check(t, a.Dispose(), nil)
	check(t, parent.Emit(0), nil)
	if trace != "abpbp" {
		t.Fatal(trace)
	}
	inactive := func(ctx veynu.Context, bus Bus) {
		_, err := New(ctx)
		check(t, err, veynu.ErrContextInactive)
		_, err = bus.On[*int](increment)
		check(t, err, veynu.ErrContextInactive)
		check(t, bus.Emit(0), veynu.ErrContextInactive)
	}
	inactive(a, left)
	check(t, root.Dispose(), nil)
	inactive(root, parent)
	inactive(b, right)
}

func TestScopes(t *testing.T) {
	root := veynu.New()
	early := must(root.Fork())
	parent := must(New(root))
	fork := must(New(must(root.Fork())))
	isolated := must(New(must(root.Isolate())))
	before := must(New(early))
	other := veynu.New()
	link := must(other.Join(root))
	joined := must(New(other))
	var trace string
	for i, b := range []Bus{parent, fork, isolated, before, joined} {
		must(b.On[int](func(int) { trace += "pfibj"[i : i+1] }))
	}
	for _, b := range []Bus{parent, fork, isolated, before, joined} {
		check(t, b.Emit(0), nil)
	}
	check(t, link.Dispose(), nil)
	check(t, must(New(other)).Emit(0), nil)
	if trace != "pfjpfjibpfj" {
		t.Fatal(trace)
	}
	runtime.KeepAlive(root)
	runtime.KeepAlive(other)
}

func TestTransientParticipation(t *testing.T) {
	for _, name := range []string{"parent", "fork"} {
		t.Run(name, func(t *testing.T) {
			root := veynu.New()
			child := must(root.Child())
			must(New(child))
			if name == "parent" {
				must(New(root))
			}
			fork := must(root.Fork())
			if name == "fork" {
				must(New(fork))
			}
			check(t, child.Dispose(), nil)
			runtime.GC()
			runtime.GC()
			parent, other := must(New(root)), must(New(fork))
			if parent.shared != other.shared {
				t.Fatal("registry split")
			}
		})
	}
}

func TestDroppedListeners(t *testing.T) {
	for _, mixed := range []bool{false, true} {
		root := veynu.New()
		b := must(New(root))
		var trace string
		var first veynu.Disposable
		if mixed {
			first = must(b.On[int](func(int) { trace += "a" }))
		}
		dropped := func() veynu.WeakContext {
			plugin := veynu.New()
			check(t, plugin.Extend(root), nil)
			p := must(New(plugin))
			for range 256 {
				must(p.On[int](func(int) { trace += "x" }))
			}
			return plugin.Downgrade()
		}()
		if mixed {
			must(b.On[int](func(int) { trace += "b" }))
		}
		for range 5 {
			runtime.GC()
			if _, ok := dropped.Upgrade(); !ok {
				break
			}
		}
		runtime.GC()
		check(t, b.Emit(0), nil)
		entries, ok := b.shared.listeners[reflect.TypeFor[int]()].([]entry[int])
		if mixed {
			if len(entries) != 2 || cap(entries) > 8 {
				t.Fatalf("retained %d/%d", len(entries), cap(entries))
			}
			check(t, first.Dispose(), nil)
			check(t, b.Emit(0), nil)
			if trace != "abb" {
				t.Fatal(trace)
			}
		} else if ok || trace != "" {
			t.Errorf("empty bucket retained %d listeners, trace %q", len(entries), trace)
		}
		runtime.KeepAlive(b)
	}
}

func TestJoinBeforeRegistries(t *testing.T) {
	receiver, target := veynu.New(), veynu.New()
	link := must(receiver.Join(target))
	local, remote := must(New(receiver)), must(New(target))
	var trace string
	must(local.On[int](func(int) { trace += "l" }))
	must(remote.On[int](func(int) { trace += "r" }))
	check(t, local.Emit(0), nil)
	check(t, remote.Emit(0), nil)
	_, err := New(receiver)
	check(t, err, veynu.ErrDuplicateService)
	check(t, link.Dispose(), nil)
	check(t, must(New(receiver)).Emit(0), nil)
	if trace != "lrl" {
		t.Fatal(trace)
	}
	runtime.KeepAlive(remote)
}

func TestRegistryAnchors(t *testing.T) {
	root := veynu.New()
	defer runtime.KeepAlive(root)
	s := must(New(root)).shared
	count := func() int {
		if must(New(root)).shared != s {
			t.Fatal("registry changed")
		}
		return len(s.anchors)
	}
	child := must(root.Child())
	for range 32 {
		must(New(root))
		must(New(child))
	}
	if n := count(); n != 2 {
		t.Fatalf("got %d anchors", n)
	}
	check(t, child.Dispose(), nil)
	defer runtime.KeepAlive(child)
	if n := count(); n != 1 {
		t.Fatalf("after dispose got %d anchors", n)
	}
	for range 64 {
		plugin := veynu.New()
		check(t, plugin.Extend(root), nil)
		must(New(plugin))
	}
	for range 20 {
		runtime.GC()
		runtime.Gosched()
		if count() == 1 {
			return
		}
	}
	t.Fatalf("after GC got %d anchors", count())
}
