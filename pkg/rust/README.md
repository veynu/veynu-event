# Veynu Event Rust

Veynu Event dispatches typed events synchronously in Rust. Disposing a Veynu context removes its subscriptions.

[English](https://github.com/veynu/veynu-event/blob/main/pkg/rust/README.md) | [简体中文](https://github.com/veynu/veynu-event/blob/main/pkg/rust/README.zh-CN.md) | [Project home](https://github.com/veynu/veynu-event)

## Installation

Requires Rust 1.95 or later. Once `veynu-event` 0.2.0 is published, run this command in your Cargo binary project.

```sh
cargo add veynu@0.5.0 veynu-event@0.2.0
```

## Usage

The app prints every reading. At or below freezing, the plugin prints a frost warning first. After the plugin unloads, the app still prints the next reading.

Replace the contents of `src/main.rs` with the following code.

```rust
use veynu::{Context, SmolStr};
use veynu_event::{Event, EventBus, action};

struct Reading {
    temperature: i32,
}

impl Event for Reading {
    fn name() -> SmolStr {
        "reading".into()
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let app = Context::new();
    let bus = EventBus::new(&app)?;
    bus.on(|r: &Reading| println!("Reading: {}", r.temperature))?;

    let plugin = app.child()?;
    EventBus::new(&plugin)?.on(
        action(|r: &Reading| println!("Frost warning: {}", r.temperature))
            .filter(|r: &Reading| r.temperature <= 0)
            .priority(100),
    )?;

    bus.emit(&Reading { temperature: -2 })?;
    plugin.dispose()?;
    bus.emit(&Reading { temperature: -3 })?;
    app.dispose()?;
    Ok(())
}
```

Run `cargo run --quiet` to see the output.

```text
Frost warning: -2
Reading: -2
Reading: -3
```

## Events and listeners

Implement `Event` for each event type and return a stable name from `name()`. Different concrete types dispatch separately even when they share a name.

Pass a closure that implements `Fn(&E) -> R + Send + Sync + 'static` to `on`, where `R` is `()` or `Flow`. Returning `()` or `Flow::Continue` continues dispatch. With `use veynu_event::Flow;`, you can register `bus.on(|_: &Reading| Flow::Stop)?;` directly.

Returning `Flow::Stop` skips all remaining filters and handlers in this `emit` call, which returns `Ok(())`. Nested and future calls are unaffected. A skipped `once` listener stays subscribed. A `once` listener that returns `Flow::Stop` has already unsubscribed.

Use `action` to add filters or set a priority. Filters run in the order you add them. The first `false` skips the remaining filters and the handler for that listener. Dispatch continues with the next listener. With `action(handler).filter(is_admin).once()`, only the first matching event per registration triggers the handler. Events that fail a filter leave the subscription active. The listener automatically unsubscribes before the handler runs, so concurrent or nested emissions can invoke it at most once. A panic in the handler leaves it unsubscribed.

Higher priorities run first. The default is 0, and ties follow registration order. For a reusable listener, implement `Action<E>` with `handle` and optionally override `matches` and `priority`.

## Scopes and lifetimes

`EventBus::new` reuses a visible listener registry or creates one. `child` shares the parent’s scope. `isolate` starts empty. `fork` and `extend` take a weak snapshot of the source scope’s own registry if it already exists. They exclude registries visible only through links and those created later.

For reliable sharing, create the parent bus before forking. Each bus, active subscription, and context that successfully calls `EventBus::new` keeps the registry alive, even on reuse. If all owners disappear before the other side obtains a bus, the snapshot can expire.

`join` affects lookup only when `EventBus::new` runs. Create the target bus first, then link a receiver with no registry of its own and create its bus. Existing buses keep their registry after unlinking. If the receiver creates its own registry while the target is empty, the target later creates an independent one. Further calls to `EventBus::new` on the receiver then fail until you unlink. To share the target registry, link a fresh isolated receiver.

Each call to `on` registers a separate listener in the bus’s context. Dropping the returned `Disposable` leaves the subscription active. Call its `dispose` method to unsubscribe early. Explicitly call `Context::dispose` to remove subscriptions from that context and its children.

## Dispatch and errors

Each `emit` takes a snapshot of the listeners and runs callbacks synchronously. Changes made inside a callback affect later emissions, including nested calls to `emit`. Concurrent emissions can call the same listener simultaneously. A panic in a filter or handler propagates and stops the current emission. The bus remains usable.

`EventBus::new`, `on`, and `emit` return `Error::ContextInactive` for an inactive context. A conflicting `veynu.event` service makes `EventBus::new` return `Error::DuplicateService`.

## Contributing

Bug reports are welcome through [GitHub Issues](https://github.com/veynu/veynu-event/issues).

## License

[MITNC 1.0 (MIT + NO CLAUDE)](https://github.com/the-shop/mitnc) — see [LICENSE](https://github.com/veynu/veynu-event/blob/main/LICENSE).
