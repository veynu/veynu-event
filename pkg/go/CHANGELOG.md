# Changelog

## [0.4.0]

### Breaking Changes

- [`ee19656`](https://github.com/veynu/veynu-event/commit/ee196568c75485594f0a057bd9a07f7c0faec5fa) Replace `event.New(ctx)` with `emitter := event.New()` and share the pointer across plugins. Pass the owning context to `emitter.On[E](ctx, handler)`. Remove error checks from `New` and `Emit`. Dispose of each plugin’s context on unload.

## [0.3.0]

### New Features

- [`84b56a0`](https://github.com/veynu/veynu-event/commit/84b56a026a3334134e9b1a091f752da35d749ed6) Return `event.Stop` from a handler to skip the remaining filters and handlers in the current emission. Use `event.ActionFlow` to configure filters, priority, or one-shot handling for these handlers.

## [0.2.0]

### New Features

- [`e83895e`](https://github.com/veynu/veynu-event/commit/e83895e0703d40188805e7d2eefc71bb25bf007f) Add `.once()` in Rust and `.Once()` in Go to run the handler only for the first matching event per registration, even during concurrent or nested emissions.

## [0.1.0]

### New Features

- [`8d515fc`](https://github.com/veynu/veynu-event/commit/8d515fc56df7fd91dc05374e36418fb8fb9d65dd) Add synchronous typed events within shared Veynu scopes, with listener filters, priority ordering, and automatic unsubscription when the subscribing context is disposed.
