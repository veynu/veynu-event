# Veynu Event Go

Dispatch events synchronously by Go type and remove a component’s listeners when you dispose of its Veynu context.

[English](README.md) | [简体中文](README.zh-CN.md) | [Project home](../../README.md)

## Installation

Requires Go 1.27.0 or later. Once v0.1.0 is published, run this command in your Go module.

```sh
go get github.com/veynu/veynu-event/pkg/go@v0.1.0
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

	bus, err := event.New(parent)
	check(err)
	_, err = bus.On[Reading](func(r Reading) {
		fmt.Println("Reading:", r.Temperature)
	})
	check(err)

	plugin, err := parent.Child()
	check(err)
	alerts, err := event.New(plugin)
	check(err)
	warning := event.Action(func(r Reading) {
		fmt.Println("Frost warning:", r.Temperature)
	}).Filter(func(r Reading) bool {
		return r.Temperature <= 0
	}).Priority(100)
	_, err = alerts.On[Reading](warning)
	check(err)

	check(bus.Emit(Reading{Temperature: -2}))
	check(plugin.Dispose())
	check(bus.Emit(Reading{Temperature: -3}))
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

Specify the event type in `bus.On[E]`. It must exactly match the type inferred or specified in `bus.Emit[E]`, including any generic type arguments. For example, `bus.Emit[any](42)` reaches only listeners for `any`. With no matching listeners, `Emit` returns `nil`.

Pass a `func(E)` or `func(E) event.Flow` to `bus.On[E]`. A plain `func(E)` always continues dispatch on normal return. A `func(E) event.Flow` can return `event.Continue` to do the same. With `event` imported from `github.com/veynu/veynu-event/pkg/go`, you can register `_, err = bus.On[Reading](func(Reading) event.Flow { return event.Stop })` directly.

Returning `event.Stop` skips all remaining filters and handlers in this `Emit` call, which returns `nil`. Nested and future calls are unaffected. A skipped `Once` listener stays subscribed. A `Once` listener that returns `event.Stop` has already unsubscribed.

Start a chain with `event.Action(handler)` for `func(E)` or `event.ActionFlow(handler)` for `func(E) event.Flow`. Each method returns a copy. Filters run in order until one returns `false`, skipping the remaining filters and the handler. Higher priorities run first. The default is zero, and ties follow registration order. With `event.ActionFlow(handler).Filter(isAdmin).Priority(100).Once()`, only the first matching event per registration triggers the handler. Events that fail a filter leave the subscription active. The listener automatically unsubscribes before the handler runs, so concurrent or nested emissions can invoke it at most once. A panic in the handler leaves it unsubscribed.

Each `Emit` calls listeners one at a time from a snapshot. Changes affect subsequent calls, including nested calls. A panic in a filter or handler propagates and stops dispatch. Concurrent calls to `Emit` can run the same callback simultaneously, so synchronize access to shared state.

## Scopes and cleanup

`event.New` reuses a visible listener registry or creates one. `Child` shares the parent’s scope. `Isolate` starts empty. `Fork` and `Extend` take a weak snapshot of the source scope’s own registry if it already exists. They exclude registries visible only through links and those created later.

For reliable sharing, create the parent bus before forking. Each bus, active subscription, and context that successfully calls `event.New` keeps the registry alive, even on reuse. If all owners disappear before the other side obtains a bus, the snapshot can expire.

`Join` affects lookup only when `event.New` runs. Create the target bus first, then link a receiver with no registry of its own and create its bus. Existing buses keep their registry after unlinking. If the receiver creates its own registry while the target is empty, the target later creates an independent one. Further calls to `event.New` on the receiver then fail until you unlink. To share the target registry, link a fresh isolated receiver.

Each `On` creates a separate subscription. Call `Dispose` on the returned handle to remove it early. The handle holds a weak reference, so keep the bus or context alive and explicitly dispose of the context to remove all its subscriptions.

`New`, `On`, and `Emit` return `veynu.ErrContextInactive` for an inactive context. Conflicting registries can cause `New` to return `veynu.ErrDuplicateService`. `On` rejects nil handlers and zero-value responders. `Filter(nil)` panics.

## API documentation and tests

Run these commands in your Go module.

```sh
go doc -all github.com/veynu/veynu-event/pkg/go
go test github.com/veynu/veynu-event/pkg/go
```

## License

[MITNC 1.0 (MIT + NO CLAUDE)](https://github.com/the-shop/mitnc) — see [LICENSE](../../LICENSE).
