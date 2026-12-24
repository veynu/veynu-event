package event

// Responder describes a handler for events of type E. Its methods return
// modified copies. The zero value has no handler and [Bus.On] rejects it.
type Responder[E any] struct {
	handle   func(E)
	filter   func(E) bool
	priority int
}

// Action returns a [Responder] with no filters and priority zero.
// [Bus.On] rejects the result if handler is nil.
func Action[E any](handler func(E)) Responder[E] { return Responder[E]{handle: handler} }

// Filter returns a copy of r with predicate appended to its filters.
// Filters run in the order added. The first false result skips the remaining
// filters and the handler for that event. Filter panics if predicate is nil.
func (r Responder[E]) Filter(predicate func(E) bool) Responder[E] {
	if predicate == nil {
		panic("event: nil filter predicate")
	}
	if previous := r.filter; previous != nil {
		r.filter = func(e E) bool { return previous(e) && predicate(e) }
	} else {
		r.filter = predicate
	}
	return r
}

// Priority returns a copy of r with the given priority. Higher priorities
// run first. Listeners with equal priority run in registration order.
// The default priority is zero, including for plain functions.
func (r Responder[E]) Priority(priority int) Responder[E] {
	r.priority = priority
	return r
}

func (r Responder[E]) callback() func(E) {
	if r.filter == nil {
		return r.handle
	}
	filter, handle := r.filter, r.handle
	return func(e E) {
		if filter(e) {
			handle(e)
		}
	}
}
