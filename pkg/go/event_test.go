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
	b := must(New(veynu.New()))
	defer runtime.KeepAlive(b)
	n := 0
	check(t, b.Emit(&n), nil)
	must(b.On[*int](increment))
	must(b.On[*int](func(p *int) { *p *= 3; n++ }))
	check(t, b.Emit(&n), nil)
	if n != 4 {
		t.Fatal(n)
	}
	var order string
	add := func(s string) func(int) { return func(int) { order += s } }
	must(b.On[int](Action(add("L")).Priority(-100)))
	must(b.On[int](add("a")))
	must(b.On[int](Action(add("H")).Priority(100)))
	must(b.On[int](Action(add("b")).Priority(0)))
	must(b.On[int](Action(add("I")).Priority(100)))
	check(t, b.Emit(0), nil)
	if order != "HIabL" {
		t.Fatal(order)
	}
}

func TestFilters(t *testing.T) {
	b := must(New(veynu.New()))
	var trace string
	must(b.On[int](Action(func(int) { trace += "h" }).
		Filter(func(n int) bool { trace += "a"; return n > 0 }).
		Filter(func(n int) bool { trace += "b"; return n > 1 })))
	for n := range 3 {
		check(t, b.Emit(n), nil)
	}
	if trace != "aababh" {
		t.Fatal(trace)
	}
}

func TestExactEventType(t *testing.T) {
	type number int
	b := must(New(veynu.New()))
	var trace string
	must(b.On[number](func(number) { trace += "n" }))
	must(b.On[int](func(int) { trace += "i" }))
	must(b.On[any](func(v any) {
		if v == nil {
			trace += "0"
		} else if v == number(1) {
			trace += "a"
		} else {
			t.Fatal(v)
		}
	}))
	check(t, b.Emit(number(1)), nil)
	check(t, b.Emit(1), nil)
	check(t, b.Emit[any](number(1)), nil)
	check(t, b.Emit[any](nil), nil)
	if trace != "nia0" {
		t.Fatal(trace)
	}
}

func TestInvalidHandlers(t *testing.T) {
	b := must(New(veynu.New()))
	var f func(int)
	if _, err := b.On[int](f); err == nil {
		t.Fatal("accepted nil function")
	}
	for _, r := range []Responder[int]{{}, Action(f), Action(f).Filter(func(int) bool { return true })} {
		if _, err := b.On[int](r); err == nil {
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
	b := must(New(veynu.New()))
	n := 0
	first := must(b.On[*int](increment))
	second := must(b.On[*int](increment))
	for i, want := range []int{2, 1, 0} {
		n = 0
		check(t, b.Emit(&n), nil)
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
		b := must(New(veynu.New()))
		marker := errors.New("panic")
		fail := Action(func(*int) { panic(marker) })
		if filter {
			fail = Action(increment).Filter(func(*int) bool { panic(marker) })
		}
		d := must(b.On[*int](fail))
		must(b.On[*int](increment))
		n := 0
		func() {
			defer func() {
				if got := recover(); got != marker {
					t.Fatalf("panic = %v", got)
				}
			}()
			_ = b.Emit(&n)
		}()
		check(t, d.Dispose(), nil)
		check(t, b.Emit(&n), nil)
		if n != 1 {
			t.Fatal(n)
		}
	}
}

func TestOnceOrder(t *testing.T) {
	b := must(New(veynu.New()))
	var trace string
	var high veynu.Disposable
	match := func(n int) bool { return n > 0 }
	must(b.On[int](Action(func(int) { trace += "n" })))
	low := must(b.On[int](Action(func(int) { trace += "l" }).Filter(match).Priority(-1).Once()))
	high = must(b.On[int](Action(func(int) {
		if !high.IsDisposed() {
			t.Fatal("still registered in handler")
		}
		trace += "h"
	}).Once().Filter(match).Priority(1)))
	check(t, b.Emit(0), nil)
	if high.IsDisposed() || low.IsDisposed() {
		t.Fatal("disposed on rejection")
	}
	check(t, b.Emit(1), nil)
	check(t, b.Emit(2), nil)
	if trace != "nhnln" || !low.IsDisposed() {
		t.Fatal(trace)
	}
}

func TestOnceReuse(t *testing.T) {
	b := must(New(veynu.New()))
	r := Action(increment).Once()
	first := must(b.On[*int](r))
	second := must(b.On[*int](r))
	n := 0
	check(t, b.Emit(&n), nil)
	check(t, b.Emit(&n), nil)
	if n != 2 || !first.IsDisposed() || !second.IsDisposed() {
		t.Fatal(n)
	}
}

func TestOnceCancel(t *testing.T) {
	root := veynu.New()
	child := must(root.Child())
	b := must(New(root))
	r := Action(increment).Once().Filter(func(n *int) bool { return *n > 0 })
	manual := must(b.On[*int](r))
	bound := must(must(New(child)).On[*int](r))
	live := must(b.On[*int](r))
	n := 0
	check(t, b.Emit(&n), nil)
	check(t, manual.Dispose(), nil)
	check(t, child.Dispose(), nil)
	if !manual.IsDisposed() || !bound.IsDisposed() || live.IsDisposed() {
		t.Fatal("unexpected cancellation state")
	}
	n = 1
	check(t, b.Emit(&n), nil)
	if n != 2 || !live.IsDisposed() {
		t.Fatal(n)
	}
}

func TestOncePanic(t *testing.T) {
	b := must(New(veynu.New()))
	var trace string
	d := must(b.On[int](Action(func(int) { trace += "h"; panic("handler") }).Once().Filter(func(n int) bool {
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
			_ = b.Emit(n)
		}()
		if d.IsDisposed() != (n == 1) {
			t.Fatalf("disposed = %v after %s panic", d.IsDisposed(), want)
		}
	}
	check(t, b.Emit(2), nil)
	if trace != "ffh" {
		t.Fatal(trace)
	}
}

func TestFlowDirect(t *testing.T) {
	b := must(New(veynu.New()))
	var trace string
	must(b.On[Flow](func(Flow) { trace += "a" }))
	must(b.On[Flow](func(f Flow) Flow { trace += "b"; return f }))
	must(b.On[Flow](Action(func(Flow) { trace += "c" }).Filter(func(Flow) bool { trace += "f"; return true })))
	must(b.On[Flow](func(Flow) { trace += "d" }))
	var zero Flow
	for _, f := range []Flow{Stop, Continue, zero} {
		check(t, b.Emit(f), nil)
	}
	if trace != "ababfcdabfcd" {
		t.Fatal(trace)
	}
}

func TestFlowFiltered(t *testing.T) {
	b := must(New(veynu.New()))
	var trace string
	must(b.On[int](ActionFlow(func(n int) Flow {
		trace += "h"
		if n == 1 {
			return Stop
		}
		return Continue
	}).Filter(func(n int) bool { return n > 0 })))
	must(b.On[int](func(int) { trace += "p" }))
	for n, want := range []string{"p", "ph", "phhp"} {
		check(t, b.Emit(n), nil)
		if trace != want {
			t.Fatalf("event %d got %q, want %q", n, trace, want)
		}
	}
}

func TestFlowOnce(t *testing.T) {
	b := must(New(veynu.New()))
	var trace string
	match := func(n int) bool { return n > 0 }
	must(b.On[int](func(int) { trace += "n" }))
	low := must(b.On[int](Action(func(int) { trace += "l" }).Filter(match).Once()))
	high := must(b.On[int](ActionFlow(func(int) Flow {
		trace += "h"
		return Stop
	}).Filter(match).Priority(1).Once()))
	check(t, b.Emit(0), nil)
	if trace != "n" || high.IsDisposed() || low.IsDisposed() {
		t.Fatal("rejected filter", trace)
	}
	check(t, b.Emit(1), nil)
	if trace != "nh" || !high.IsDisposed() || low.IsDisposed() {
		t.Fatal("stopping emission", trace)
	}
	check(t, b.Emit(2), nil)
	if trace != "nhnl" || !low.IsDisposed() {
		t.Fatal("next emission", trace)
	}
}

func TestFlowNilHandler(t *testing.T) {
	b := must(New(veynu.New()))
	var f func(int) Flow
	if _, err := b.On[int](f); err == nil {
		t.Fatal("accepted nil Flow handler")
	}
	if _, err := b.On[int](ActionFlow(f)); err == nil {
		t.Fatal("accepted nil ActionFlow handler")
	}
}
