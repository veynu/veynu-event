# Veynu Event Go

Dispatch events synchronously by Go type and remove a component’s listeners when you dispose of its Veynu context.

[English](README.md) | [简体中文](README.zh-CN.md) | [Project home](../../README.md)

## Installation

Requires Go 1.27.0 or later. Run this command in your Go module.

```sh
go get github.com/veynu/veynu-event/pkg/go
```

## Quick start

The parent prints every reading. At or below zero, a child plugin prints a frost warning first. Disposing of the plugin removes only the warning.

Save this as `example.go` in your Go module.

```go
package main

import (
	"fmt"

	"github.com/veynu/veynu-event/pkg/go"
	"github.com/veynu/veynu/pkg/go"
)

type Reading struct {
	Temperature int
}

func check(err error) {
	if err != nil {
		panic(err)
	}
}

func main() {
	parent := veynu.New()
	defer func() { check(parent.Dispose()) }()

	emitter := event.New()
	_, err := emitter.On[Reading](parent, func(r Reading) {
		fmt.Println("Reading:", r.Temperature)
	})
	check(err)

	plugin, err := parent.Child()
	check(err)
	warning := event.Action(func(r Reading) {
		fmt.Println("Frost warning:", r.Temperature)
	}).Filter(func(r Reading) bool {
		return r.Temperature <= 0
	}).Priority(100)
	_, err = emitter.On[Reading](plugin, warning)
	check(err)

	emitter.Emit(Reading{Temperature: -2})
	check(plugin.Dispose())
	emitter.Emit(Reading{Temperature: -3})
}
```

Run the example in the same module.

```sh
go run example.go
```

Expected output

```text
Frost warning: -2
Reading: -2
Reading: -3
```

## Listeners and dispatch

The type in `emitter.On[E]` must exactly match the static type inferred or specified in `emitter.Emit[E]`, including generic type arguments. A type alias matches its original type. Both `emitter.Emit[any](42)` and `emitter.Emit[any](nil)` reach only listeners for `any`. `Emit` returns no value.

Pass the owning context and a `func(E)` or `func(E) event.Flow` to `emitter.On[E]`. A plain `func(E)` always continues dispatch on normal return. A `func(E) event.Flow` can return `event.Continue` to do the same. With `event` imported from `github.com/veynu/veynu-event/pkg/go`, you can register `_, err = emitter.On[Reading](parent, func(Reading) event.Flow { return event.Stop })` directly.

Returning `event.Stop` skips all remaining filters and handlers in this `Emit` call. Nested and future calls are unaffected. A skipped `Once` listener stays subscribed. A `Once` listener that returns `event.Stop` has already unsubscribed.

Start a chain with `event.Action(handler)` for `func(E)` or `event.ActionFlow(handler)` for `func(E) event.Flow`. Each method returns a copy. Filters run in order until one returns `false`, skipping the remaining filters and the handler. Higher priorities run first. The default is zero, and ties follow registration order. With `event.ActionFlow(handler).Filter(isAdmin).Priority(100).Once()`, only the first matching event per registration triggers the handler. Events that fail a filter leave the subscription active. The listener automatically unsubscribes before the handler runs, so concurrent or nested emissions can invoke it at most once. A panic in the handler leaves it unsubscribed.

Each `Emit` calls listeners one at a time from a snapshot. Changes affect subsequent calls, including nested calls. A panic in a filter or handler propagates and stops dispatch. Concurrent calls to `Emit` can run the same callback simultaneously, so synchronize access to shared state.

## Sharing and cleanup

`event.New()` returns an `*event.Emitter`. The zero value of `event.Emitter` is also ready to use. Share the same pointer across components. Emitters are independent of the service registry, so linking service scopes leaves listeners separate.

Keep the emitter and each owning `veynu.Context` alive. `emitter.On[E](ctx, handler)` returns `(veynu.Disposable, error)`. Call `Dispose` on the returned handle to cancel one subscription. Explicitly call `plugin.Dispose()` on unload to remove all of that plugin’s listeners.

`On` returns `veynu.ErrContextInactive` for an inactive context. `On` rejects nil handlers and zero-value responders. `Filter(nil)` panics.

## API documentation and tests

Run these commands in your Go module.

```sh
go doc -all github.com/veynu/veynu-event/pkg/go
go test github.com/veynu/veynu-event/pkg/go
```

## License

[MITNC 1.0 (MIT + NO CLAUDE)](https://github.com/the-shop/mitnc) — see [LICENSE](../../LICENSE).
