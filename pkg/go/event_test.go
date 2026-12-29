package event

import (
	"errors"
	"runtime"
	"testing"

	"github.com/veynu/veynu/pkg/go"
)

func must[T any](v T, err error) T {
	if err != nil {
		panic(err)
	}
	return v
}

func check(t *testing.T, err, want error) {
	t.Helper()
	if !errors.Is(err, want) {
		t.Fatalf("got %v, want %v", err, want)
	}
}

func increment(n *int) { (*n)++ }

func TestHandlerOrder(t *testing.T) {
	ctx := veynu.New()
	defer runtime.KeepAlive(ctx)
	b := New()
	n := 0
	b.Emit(&n)
	must(b.On[*int](ctx, increment))
	must(b.On[*int](ctx, func(p *int) { *p *= 3; n++ }))
	b.Emit(&n)
	if n != 4 {
		t.Fatal(n)
	}
	var order string
	add := func(s string) func(int) { return func(int) { order += s } }
	must(b.On[int](ctx, Action(add("L")).Priority(-100)))
	must(b.On[int](ctx, add("a")))
	must(b.On[int](ctx, Action(add("H")).Priority(100)))
	must(b.On[int](ctx, Action(add("b")).Priority(0)))
	must(b.On[int](ctx, Action(add("I")).Priority(100)))
	b.Emit(0)
	if order != "HIabL" {
		t.Fatal(order)
	}
}

func TestFilters(t *testing.T) {
	ctx := veynu.New()
	defer runtime.KeepAlive(ctx)
	b := New()
	var trace string
	must(b.On[int](ctx, Action(func(int) { trace += "h" }).
		Filter(func(n int) bool { trace += "a"; return n > 0 }).
		Filter(func(n int) bool { trace += "b"; return n > 1 })))
	for n := range 3 {
		b.Emit(n)
	}
	if trace != "aababh" {
		t.Fatal(trace)
	}
}

func TestExactEventType(t *testing.T) {
	type number int
	ctx := veynu.New()
	defer runtime.KeepAlive(ctx)
	b := New()
	var trace string
	must(b.On[number](ctx, func(number) { trace += "n" }))
	must(b.On[int](ctx, func(int) { trace += "i" }))
	must(b.On[any](ctx, func(v any) {
		if v == nil {
			trace += "0"
		} else if v == number(1) {
			trace += "a"
		} else {
			t.Fatal(v)
		}
	}))
	b.Emit(number(1))
	b.Emit(1)
	b.Emit[any](number(1))
	b.Emit[any](nil)
	if trace != "nia0" {
		t.Fatal(trace)
	}
}

func TestInvalidHandlers(t *testing.T) {
	ctx := veynu.New()
	defer runtime.KeepAlive(ctx)
	b := New()
	var f func(int)
	if _, err := b.On[int](ctx, f); err == nil {
		t.Fatal("accepted nil function")
	}
	for _, r := range []Responder[int]{{}, Action(f), Action(f).Filter(func(int) bool { return true })} {
		if _, err := b.On[int](ctx, r); err == nil {
			t.Fatal("accepted nil responder handler")
		}
	}
	defer func() {
		if recover() == nil {
			t.Fatal("accepted nil filter")
		}
	}()
	Action(increment).Filter(nil)
}

func TestDisposeDuplicate(t *testing.T) {
	ctx := veynu.New()
	defer runtime.KeepAlive(ctx)
	b := New()
	n := 0
	first := must(b.On[*int](ctx, increment))
	second := must(b.On[*int](ctx, increment))
	for i, want := range []int{2, 1, 0} {
		n = 0
		b.Emit(&n)
		if n != want {
			t.Fatalf("step %d got %d, want %d", i, n, want)
		}
		if i == 0 {
			check(t, first.Dispose(), nil)
			check(t, first.Dispose(), nil)
		} else {
			check(t, second.Dispose(), nil)
		}
	}
}

func TestPanicPropagation(t *testing.T) {
	for _, filter := range []bool{false, true} {
		ctx := veynu.New()
		defer runtime.KeepAlive(ctx)
		b := New()
		marker := errors.New("panic")
		fail := Action(func(*int) { panic(marker) })
		if filter {
			fail = Action(increment).Filter(func(*int) bool { panic(marker) })
		}
		d := must(b.On[*int](ctx, fail))
		must(b.On[*int](ctx, increment))
		n := 0
		func() {
			defer func() {
				if got := recover(); got != marker {
					t.Fatalf("panic = %v", got)
				}
			}()
			b.Emit(&n)
		}()
		check(t, d.Dispose(), nil)
		b.Emit(&n)
		if n != 1 {
			t.Fatal(n)
		}
	}
}

func TestOnceOrder(t *testing.T) {
	ctx := veynu.New()
	defer runtime.KeepAlive(ctx)
	b := New()
	var trace string
	var high veynu.Disposable
	match := func(n int) bool { return n > 0 }
	must(b.On[int](ctx, Action(func(int) { trace += "n" })))
	low := must(b.On[int](ctx, Action(func(int) { trace += "l" }).Filter(match).Priority(-1).Once()))
	high = must(b.On[int](ctx, Action(func(int) {
		if !high.IsDisposed() {
			t.Fatal("still registered in handler")
		}
		trace += "h"
	}).Once().Filter(match).Priority(1)))
	b.Emit(0)
	if high.IsDisposed() || low.IsDisposed() {
		t.Fatal("disposed on rejection")
	}
	b.Emit(1)
	b.Emit(2)
	if trace != "nhnln" || !low.IsDisposed() {
		t.Fatal(trace)
	}
}

func TestOnceReuse(t *testing.T) {
	ctx := veynu.New()
	defer runtime.KeepAlive(ctx)
	b := New()
	r := Action(increment).Once()
	first := must(b.On[*int](ctx, r))
	second := must(b.On[*int](ctx, r))
	n := 0
	b.Emit(&n)
	b.Emit(&n)
	if n != 2 || !first.IsDisposed() || !second.IsDisposed() {
		t.Fatal(n)
	}
}

func TestOnceCancel(t *testing.T) {
	ctx := veynu.New()
	child := must(ctx.Child())
	defer runtime.KeepAlive(ctx)
	b := New()
	r := Action(increment).Once().Filter(func(n *int) bool { return *n > 0 })
	manual := must(b.On[*int](ctx, r))
	bound := must(b.On[*int](child, r))
	live := must(b.On[*int](ctx, r))
	n := 0
	b.Emit(&n)
	check(t, manual.Dispose(), nil)
	check(t, child.Dispose(), nil)
	if !manual.IsDisposed() || !bound.IsDisposed() || live.IsDisposed() {
		t.Fatal("unexpected cancellation state")
	}
	n = 1
	b.Emit(&n)
	if n != 2 || !live.IsDisposed() {
		t.Fatal(n)
	}
}

func TestOncePanic(t *testing.T) {
	ctx := veynu.New()
	defer runtime.KeepAlive(ctx)
	b := New()
	var trace string
	d := must(b.On[int](ctx, Action(func(int) { trace += "h"; panic("handler") }).Once().Filter(func(n int) bool {
		trace += "f"
		if n == 0 {
			panic("filter")
		}
		return true
	})))
	for n, want := range []string{"filter", "handler"} {
		func() {
			defer func() {
				if got := recover(); got != want {
					t.Fatalf("panic = %v, want %s", got, want)
				}
			}()
			b.Emit(n)
		}()
		if d.IsDisposed() != (n == 1) {
			t.Fatalf("disposed = %v after %s panic", d.IsDisposed(), want)
		}
	}
	b.Emit(2)
	if trace != "ffh" {
		t.Fatal(trace)
	}
}

func TestFlowDirect(t *testing.T) {
	ctx := veynu.New()
	defer runtime.KeepAlive(ctx)
	b := New()
	var trace string
	must(b.On[Flow](ctx, func(Flow) { trace += "a" }))
	must(b.On[Flow](ctx, func(f Flow) Flow { trace += "b"; return f }))
	must(b.On[Flow](ctx, Action(func(Flow) { trace += "c" }).Filter(func(Flow) bool { trace += "f"; return true })))
	must(b.On[Flow](ctx, func(Flow) { trace += "d" }))
	var zero Flow
	for _, f := range []Flow{Stop, Continue, zero} {
		b.Emit(f)
	}
	if trace != "ababfcdabfcd" {
		t.Fatal(trace)
	}
}

func TestFlowFiltered(t *testing.T) {
	ctx := veynu.New()
	defer runtime.KeepAlive(ctx)
	b := New()
	var trace string
	must(b.On[int](ctx, ActionFlow(func(n int) Flow {
		trace += "h"
		if n == 1 {
			return Stop
		}
		return Continue
	}).Filter(func(n int) bool { return n > 0 })))
	must(b.On[int](ctx, func(int) { trace += "p" }))
	for n, want := range []string{"p", "ph", "phhp"} {
		b.Emit(n)
		if trace != want {
			t.Fatalf("event %d got %q, want %q", n, trace, want)
		}
	}
}

func TestFlowOnce(t *testing.T) {
	ctx := veynu.New()
	defer runtime.KeepAlive(ctx)
	b := New()
	var trace string
	match := func(n int) bool { return n > 0 }
	must(b.On[int](ctx, func(int) { trace += "n" }))
	low := must(b.On[int](ctx, Action(func(int) { trace += "l" }).Filter(match).Once()))
	high := must(b.On[int](ctx, ActionFlow(func(int) Flow {
		trace += "h"
		return Stop
	}).Filter(match).Priority(1).Once()))
	b.Emit(0)
	if trace != "n" || high.IsDisposed() || low.IsDisposed() {
		t.Fatal("rejected filter", trace)
	}
	b.Emit(1)
	if trace != "nh" || !high.IsDisposed() || low.IsDisposed() {
		t.Fatal("stopping emission", trace)
	}
	b.Emit(2)
	if trace != "nhnl" || !low.IsDisposed() {
		t.Fatal("next emission", trace)
	}
}

func TestFlowNilHandler(t *testing.T) {
	ctx := veynu.New()
	defer runtime.KeepAlive(ctx)
	b := New()
	var f func(int) Flow
	if _, err := b.On[int](ctx, f); err == nil {
		t.Fatal("accepted nil Flow handler")
	}
	if _, err := b.On[int](ctx, ActionFlow(f)); err == nil {
		t.Fatal("accepted nil ActionFlow handler")
	}
}
