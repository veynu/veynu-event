package event

import (
	"reflect"
	"slices"
	"sort"
	"weak"

	"github.com/veynu/veynu/pkg/go"
)

type entry[E any] struct {
	priority int
	listener weak.Pointer[func(E) Flow]
}

func (e *Emitter) insert[E any](ctx veynu.Context, listener *func(E) Flow, priority int) {
	key := reflect.TypeFor[E]()
	target := weak.Make(listener)
	e.mu.Lock()
	defer e.mu.Unlock()
	if !ctx.IsActive() {
		return
	}
	if e.listeners == nil {
		e.listeners = make(map[reflect.Type]any)
	}
	entries, _ := e.listeners[key].([]entry[E])
	entries = slices.DeleteFunc(entries, func(item entry[E]) bool { return item.listener.Value() == nil })
	i := sort.Search(len(entries), func(i int) bool { return entries[i].priority < priority })
	e.listeners[key] = slices.Insert(entries, i, entry[E]{priority, target})
}

func (e *Emitter) remove[E any](listener *func(E) Flow) {
	key := reflect.TypeFor[E]()
	e.mu.Lock()
	defer e.mu.Unlock()
	entries, _ := e.listeners[key].([]entry[E])
	entries = slices.DeleteFunc(entries, func(item entry[E]) bool { return item.listener.Value() == listener })
	if len(entries) == 0 {
		delete(e.listeners, key)
	} else {
		e.listeners[key] = entries
	}
}

func (e *Emitter) snapshot[E any](listeners []func(E) Flow) []func(E) Flow {
	e.mu.Lock()
	defer e.mu.Unlock()
	key := reflect.TypeFor[E]()
	entries, _ := e.listeners[key].([]entry[E])
	if len(entries) > cap(listeners) {
		listeners = make([]func(E) Flow, 0, len(entries))
	}
	for i, item := range entries {
		if listener := item.listener.Value(); listener != nil {
			if len(listeners) != i {
				entries[len(listeners)] = item
			}
			listeners = append(listeners, *listener)
		}
	}
	if n := len(listeners); n < len(entries) {
		if n == 0 {
			delete(e.listeners, key)
		} else {
			clear(entries[n:])
			entries = entries[:n]
			if cap(entries) > 4*n {
				entries = slices.Clone(entries)
			}
			e.listeners[key] = entries
		}
	}
	return listeners
}
