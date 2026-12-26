package event

import (
	"errors"
	"reflect"
	"runtime"
	"slices"
	"sort"
	"sync"
	"weak"

	"github.com/veynu/veynu/pkg/go"
)

type shared struct {
	ref       *sharedRef
	mu        sync.Mutex
	anchors   map[veynu.WeakContext]struct{}
	listeners map[reflect.Type]any
}

type sharedRef struct {
	owner  veynu.Context
	mu     sync.Mutex
	target weak.Pointer[shared]
}

func resolve(ctx veynu.Context) (*shared, error) {
	for {
		if !ctx.IsActive() {
			return nil, veynu.ErrContextInactive
		}
		ref, ok, err := ctx.Get[*sharedRef]()
		if err != nil {
			return nil, err
		}
		if !ok {
			ref = &sharedRef{owner: veynu.New()}
			if _, err = ref.owner.Provide(ref); err != nil {
				return nil, err
			}
			if err = ctx.Extend(ref.owner); errors.Is(err, veynu.ErrDuplicateService) {
				continue
			} else if err != nil {
				return nil, err
			}
		}
		ref.mu.Lock()
		defer ref.mu.Unlock()
		s := ref.target.Value()
		if s == nil {
			s = &shared{ref: ref, listeners: make(map[reflect.Type]any), anchors: make(map[veynu.WeakContext]struct{})}
			ref.target = weak.Make(s)
		}
		if err := s.anchor(ctx); err != nil {
			return nil, err
		}
		return s, nil
	}
}

func (s *shared) anchor(ctx veynu.Context) error {
	for key := range s.anchors {
		if owner, ok := key.Upgrade(); !ok || !owner.IsActive() {
			delete(s.anchors, key)
		}
	}
	if !ctx.IsActive() {
		return veynu.ErrContextInactive
	}
	key := ctx.Downgrade()
	if _, ok := s.anchors[key]; ok {
		return nil
	}
	if _, err := ctx.Effect(func() { runtime.KeepAlive(s) }); err != nil {
		return err
	}
	s.anchors[key] = struct{}{}
	return nil
}

type entry[E any] struct {
	priority int
	listener weak.Pointer[func(E) Flow]
}

func (s *shared) insert[E any](listener *func(E) Flow, priority int) {
	key := reflect.TypeFor[E]()
	target := weak.Make(listener)
	s.mu.Lock()
	defer s.mu.Unlock()
	entries, _ := s.listeners[key].([]entry[E])
	entries = slices.DeleteFunc(entries, func(e entry[E]) bool { return e.listener.Value() == nil })
	i := sort.Search(len(entries), func(i int) bool { return entries[i].priority < priority })
	s.listeners[key] = slices.Insert(entries, i, entry[E]{priority, target})
}

func (s *shared) remove[E any](listener *func(E) Flow) {
	key := reflect.TypeFor[E]()
	s.mu.Lock()
	defer s.mu.Unlock()
	entries := s.listeners[key].([]entry[E])
	entries = slices.DeleteFunc(entries, func(e entry[E]) bool { return e.listener.Value() == listener })
	if len(entries) == 0 {
		delete(s.listeners, key)
	} else {
		s.listeners[key] = entries
	}
}

func (s *shared) get[E any]() []func(E) Flow {
	s.mu.Lock()
	defer s.mu.Unlock()
	key := reflect.TypeFor[E]()
	entries, _ := s.listeners[key].([]entry[E])
	var listeners []func(E) Flow
	for i, e := range entries {
		if listener := e.listener.Value(); listener != nil {
			if listeners == nil {
				listeners = make([]func(E) Flow, 0, len(entries)-i)
			}
			if len(listeners) != i {
				entries[len(listeners)] = e
			}
			listeners = append(listeners, *listener)
		}
	}
	if n := len(listeners); n < len(entries) {
		if n == 0 {
			delete(s.listeners, key)
		} else {
			clear(entries[n:])
			entries = entries[:n]
			if cap(entries) > 4*n {
				entries = slices.Clone(entries)
			}
			s.listeners[key] = entries
		}
	}
	return listeners
}
