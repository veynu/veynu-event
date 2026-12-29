// Package event dispatches events synchronously by declared type.
// Each subscription belongs to the lifetime of the context that registered it.
package event

import (
	"errors"
	"reflect"
	"runtime"
	"sync"
	"weak"

	"github.com/veynu/veynu/pkg/go"
)

// Flow controls whether dispatch continues after a handler returns.
type Flow uint8

const (
	Continue Flow = iota
	Stop
)

type handler[E any] interface {
	func(E) | func(E) Flow | Responder[E]
}

// Emitter dispatches events to registered listeners. The zero value is ready
// for use. An Emitter must not be copied after first use.
//
// Emitter methods are safe for concurrent use. Concurrent calls to [Emitter.Emit]
// may run the same filter or handler concurrently. Callers must synchronize
// access to shared state.
type Emitter struct {
	mu        sync.Mutex
	listeners map[reflect.Type]any
}

// New returns an empty [Emitter].
func New() *Emitter { return &Emitter{} }

// On registers h for events of type E. Specify E explicitly, as in
// e.On[int](ctx, h). The handler must be func(E), func(E) Flow, or Responder[E].
// Each call creates a separate subscription. Disposing the returned
// veynu.Disposable or the context removes that subscription.
//
// On returns an error for a nil handler, including a zero [Responder],
// and veynu.ErrContextInactive if the context is inactive. If disposal
// cancels registration during setup, On can return a disposed handle
// and nil. Keep the owning context alive while listening, since
// the handle holds only a weak reference.
func (e *Emitter) On[E any, H handler[E]](ctx veynu.Context, h H) (veynu.Disposable, error) {
	var r Responder[E]
	switch a := any(h).(type) {
	case func(E):
		r = Action(a)
	case func(E) Flow:
		r = ActionFlow(a)
	case Responder[E]:
		r = a
	}
	if r.handle == nil {
		return veynu.Disposable{}, errors.New("event: nil handler")
	}
	defer runtime.KeepAlive(ctx)
	owner := weak.Make(e)
	var listener func(E) Flow
	d, err := ctx.EffectWith(func(d veynu.Disposable) func() {
		listener = r.callback(d)
		return func() {
			if emitter := owner.Value(); emitter != nil {
				emitter.remove(&listener)
			}
		}
	})
	if err == nil {
		e.insert(ctx, &listener, r.priority)
	}
	return d, err
}

// Emit calls listeners registered for exactly E, in [Responder.Priority]
// order. For example, e.Emit[any](42) reaches only listeners for any.
// A nil value of E is delivered like any other value.
//
// Emit takes a snapshot and calls its listeners one at a time. Adding or
// removing listeners leaves that snapshot unchanged. Once a [Responder.Once]
// listener is claimed, subsequent visits in any snapshot skip its filters
// and handler. A nested call to Emit takes a fresh snapshot.
// Returning [Stop] skips all remaining filters and handlers for this call only.
// A panic in a filter or handler propagates and
// stops the remaining calls.
func (e *Emitter) Emit[E any](value E) {
	var buffer [128]func(E) Flow
	for _, listener := range e.snapshot(buffer[:0]) {
		if listener(value) == Stop {
			break
		}
	}
}
