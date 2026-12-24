# Changelog

## [0.2.0]

### Breaking Changes

- [`e70edb1`](https://github.com/veynu/veynu-event/commit/e70edb17d7be2ae8d050e56284a80b797d20281c) Update your `veynu` dependency to `0.5.0`. The event API now uses `Context`, `Disposable`, and `Error` from `veynu` 0.5, which are incompatible with their 0.4 counterparts.

## [0.1.0]

### New Features

- [`8d515fc`](https://github.com/veynu/veynu-event/commit/8d515fc56df7fd91dc05374e36418fb8fb9d65dd) Add synchronous typed events within shared Veynu scopes, with listener filters, priority ordering, and automatic unsubscription when the subscribing context is disposed.
