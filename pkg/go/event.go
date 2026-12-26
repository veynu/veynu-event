// Package event dispatches events synchronously by declared type within
// veynu.Context scopes. Each subscription belongs to the lifetime of
// the context that registered it.
package event

import (
	"errors"
	"runtime"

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

// Bus pairs a context with a shared registry of listeners. Copies share
// both. The zero Bus has an inactive context.
//
// Bus methods are safe for concurrent use. Concurrent calls to [Bus.Emit]
// may run the same filter or handler concurrently. Callers must synchronize
// access to shared state.
type Bus struct {
	ctx    veynu.Context
	shared *shared
}

// New returns a [Bus] for ctx, creating a registry if none is visible.
// Children share the parent’s scope. Isolated contexts start empty.
// Fork and Extend take a weak snapshot of an existing local registry,
// excluding linked registries and later creations. Create the parent bus
// before forking. Buses, active subscriptions, and each context that calls
// New successfully keep the registry alive, even on reuse.
// If all owners disappear before the other side obtains a bus, the
// snapshot can expire.
//
// Join affects lookup only during New. Create the target bus first,
// then link a receiver without a local registry and create its bus.
// Unlinking leaves existing buses bound to their registries. If the
// receiver creates a local registry while the target is empty, the target
// later creates an independent one. Further New calls on the
// receiver fail until unlinking. To share, link a fresh isolated receiver.
//
// New returns veynu.ErrContextInactive if ctx is inactive or
// veynu.ErrDuplicateService if visible registries conflict.
func New(ctx veynu.Context) (Bus, error) {
	s, err := resolve(ctx)
	if err != nil {
		return Bus{}, err
	}
	return Bus{ctx, s}, nil
}

// On registers h for events of type E. Specify E explicitly, as in
// b.On[int](h). The handler must be func(E), func(E) Flow, or Responder[E].
// Each call creates a separate subscription. Disposing the returned
// veynu.Disposable or the context removes that subscription.
//
// On returns an error for a nil handler, including a zero [Responder],
// and veynu.ErrContextInactive if the context is inactive. If disposal
// cancels registration during setup, On can return a disposed handle
// and nil. Keep the owning context or bus alive while listening, since
// the handle holds only a weak reference.
func (b Bus) On[E any, H handler[E]](h H) (veynu.Disposable, error) {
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
	s := b.shared
	return b.ctx.EffectWith(func(d veynu.Disposable) func() {
		listener := r.callback(d)
		s.insert(&listener, r.priority)
		return func() { s.remove(&listener) }
	})
}

// Emit calls listeners registered for exactly E, in [Responder.Priority]
// order. For example, b.Emit[any](42) reaches only listeners for any.
// A nil value of E is delivered like any other value.
//
// Emit takes a snapshot and calls its listeners one at a time. Adding or
// removing listeners leaves that snapshot unchanged. Once a [Responder.Once]
// listener is claimed, subsequent visits in any snapshot skip its filters
// and handler. A nested call to Emit takes a fresh snapshot.
// Returning [Stop] skips all remaining filters and handlers for this call only.
// A panic in a filter or handler propagates and
// stops the remaining calls.
//
// Emit returns veynu.ErrContextInactive if the context is inactive at
// entry. Otherwise it returns nil, even if there are no listeners.
func (b Bus) Emit[E any](event E) error {
	defer runtime.KeepAlive(b)
	if !b.ctx.IsActive() {
		return veynu.ErrContextInactive
	}
	for _, listener := range b.shared.get[E]() {
		if listener(event) == Stop {
			break
		}
	}
	return nil
}
