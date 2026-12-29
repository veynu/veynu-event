# Changelog

## [0.8.0]

### Breaking Changes

- [`5559480`](https://github.com/veynu/veynu-event/commit/55594804232fad7db10c1c14565e55acad58f0ee) Route events by concrete Rust type. Remove manual `impl Event` blocks and calls to `Event::name()`. Every `Send + Sync + 'static` type now implements `Event` automatically. Type aliases share a route. Use a newtype to give a payload its own route.

## [0.7.0]

### Breaking Changes

- [`ed4b59d`](https://github.com/veynu/veynu-event/commit/ed4b59d32384ccca102273e1ed0993562afbc179) Replace `EventBus` with a shared `Arc<EventEmitter>`. Create it with `Arc::new(EventEmitter::default())`, keep the emitter alive, and register listeners with `emitter.on(&ctx, handler)?`. The context owns cleanup. Call `emitter.emit(&event)` without `?`.
    
    Move custom `Action::dispatch` logic into `Action::handle` and return `Flow::Continue` or `Flow::Stop`. Closures can still return `()`.

## [0.6.0]

### Breaking Changes

- [`962913f`](https://github.com/veynu/veynu-event/commit/962913f11447a3229024659d7b2cfda255d842d1) Upgrade to `veynu` 0.6 and call `dispose()` directly to cancel a subscription. `Disposable::is_disposed()` is no longer available.

## [0.5.0]

### Breaking Changes

- [`84b56a0`](https://github.com/veynu/veynu-event/commit/84b56a026a3334134e9b1a091f752da35d749ed6) Return `Flow::Stop` from a handler to skip the remaining filters and handlers in the current `emit` call.
    
    Replace `action::<E, _>` with `action::<E, _, _>` to infer the handler's return type. In Rust 2024, closures that only panic may need an explicit `-> ()` return type.

## [0.4.0]

### Breaking Changes

- [`b39e2bc`](https://github.com/veynu/veynu-event/commit/b39e2bcf297a9163e0b434b2487cbc2d022131ed) Rename `Action::is_once` to `Action::once`. When upgrading from 0.3 to 0.4, rename custom overrides and calls. Use `Action::once(&builder)` to read the flag. The existing `builder.once()` still enables one-shot handling.

## [0.3.0]

### New Features

- [`e83895e`](https://github.com/veynu/veynu-event/commit/e83895e0703d40188805e7d2eefc71bb25bf007f) Add `.once()` in Rust and `.Once()` in Go to run the handler only for the first matching event per registration, even during concurrent or nested emissions.

## [0.2.0]

### Breaking Changes

- [`e70edb1`](https://github.com/veynu/veynu-event/commit/e70edb17d7be2ae8d050e56284a80b797d20281c) Update your `veynu` dependency to `0.5.0`. The event API now uses `Context`, `Disposable`, and `Error` from `veynu` 0.5, which are incompatible with their 0.4 counterparts.

## [0.1.0]

### New Features

- [`8d515fc`](https://github.com/veynu/veynu-event/commit/8d515fc56df7fd91dc05374e36418fb8fb9d65dd) Add synchronous typed events within shared Veynu scopes, with listener filters, priority ordering, and automatic unsubscription when the subscribing context is disposed.
