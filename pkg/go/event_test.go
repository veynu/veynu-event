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
