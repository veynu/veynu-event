# Veynu Event Rust

Veynu Event dispatches typed events synchronously in Rust. The app and its plugins can share one `EventEmitter`.

[English](https://github.com/veynu/veynu-event/blob/main/pkg/rust/README.md) | [简体中文](https://github.com/veynu/veynu-event/blob/main/pkg/rust/README.zh-CN.md) | [Project home](https://github.com/veynu/veynu-event)

## Installation

Requires Rust 1.95 or later.

```sh
cargo add veynu veynu-event
```

## Usage

The app prints every reading. At or below freezing, the plugin prints a frost warning first. After the plugin unloads, the app still prints the next reading.

Replace the contents of `src/main.rs` with the following code.

```rust
use std::sync::Arc;

use veynu::Context;
use veynu_event::{Event, EventEmitter, SmolStr, action};

struct Reading {
    temperature: i32,
}

impl Event for Reading {
    fn name() -> SmolStr {
        "reading".into()
    }
}

fn main() -> veynu::Result<()> {
    let ctx = Context::new();
    let plugin = ctx.fork()?;
    let emitter = Arc::new(EventEmitter::default());
    emitter.on(&ctx, |r: &Reading| println!("Reading: {}", r.temperature))?;
    emitter.on(
        &plugin,
        action(|r: &Reading| println!("Frost warning: {}", r.temperature))
            .filter(|r: &Reading| r.temperature <= 0)
            .priority(100),
    )?;

    emitter.emit(&Reading { temperature: -2 });
    plugin.dispose()?;
    emitter.emit(&Reading { temperature: -3 });
    ctx.dispose()?;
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

Implement `Event` for each payload type. The stable name returned by `Event::name()` selects listeners. A listener runs only when the concrete payload type also matches.

Pass a closure that implements `Fn(&E) -> R + Send + Sync + 'static` to `on`, where `R` is `()` or `Flow`. Returning `()` or `Flow::Continue` continues dispatch. With `use veynu_event::Flow;`, you can register `emitter.on(&ctx, |_: &Reading| Flow::Stop)?;` directly.

Returning `Flow::Stop` skips all remaining filters and handlers in this `emit` call. Nested and future calls are unaffected. A skipped `once` listener stays subscribed. A `once` listener that returns `Flow::Stop` has already unsubscribed.

Use `action` to add filters or set a priority. Filters run in the order you add them. The first `false` skips the remaining filters and the handler for that listener. Dispatch continues with the next listener. With `action(handler).filter(is_admin).once()`, only the first matching event per registration triggers the handler. Events that fail a filter leave the subscription active. The listener automatically unsubscribes before the handler runs, so concurrent or nested emissions can invoke it at most once. A panic in the handler leaves it unsubscribed.

Higher priorities run first. The default is 0, and ties follow registration order. For a reusable listener, implement `Action<E>` with `handle` returning `Flow` and optionally override `matches` and `priority`.

## Sharing and subscription lifetimes

Use `Arc::clone(&emitter)` to share one `EventEmitter` across contexts. Calling `ctx.dispose()?` removes subscriptions owned by that context and its descendants. Disposing a child leaves subscriptions in its parent and sibling contexts active.

`on` returns `veynu::Result<veynu::Disposable>`. Dropping the handle leaves the subscription active. The cleanup callback does not keep the emitter alive. To cancel one listener early, save its handle and call `handle.dispose()?`. You can specify the event type explicitly with `let handle = emitter.on::<Reading, _>(&ctx, handler)?;`.

## Dispatch

Each `emit` takes a snapshot of the listeners and runs callbacks synchronously. Changes made inside a callback affect later emissions, including nested calls to `emit`. Concurrent emissions can call the same listener simultaneously. A panic in a filter or handler propagates and stops the current emission. The emitter remains usable.

## Contributing

Bug reports are welcome through [GitHub Issues](https://github.com/veynu/veynu-event/issues).

## License

[MITNC 1.0 (MIT + NO CLAUDE)](https://github.com/the-shop/mitnc) — see [LICENSE](https://github.com/veynu/veynu-event/blob/main/LICENSE).
