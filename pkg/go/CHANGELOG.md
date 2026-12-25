# Changelog

## [0.2.0]

### New Features

- [`e83895e`](https://github.com/veynu/veynu-event/commit/e83895e0703d40188805e7d2eefc71bb25bf007f) Add `.once()` in Rust and `.Once()` in Go to run the handler only for the first matching event per registration, even during concurrent or nested emissions.

## [0.1.0]

### New Features

- [`8d515fc`](https://github.com/veynu/veynu-event/commit/8d515fc56df7fd91dc05374e36418fb8fb9d65dd) Add synchronous typed events within shared Veynu scopes, with listener filters, priority ordering, and automatic unsubscription when the subscribing context is disposed.
