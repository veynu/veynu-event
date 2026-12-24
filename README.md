# Veynu Event

Veynu Event delivers typed events synchronously in Rust and Go and ties subscriptions to Veynu contexts.

[English](README.md) | [简体中文](README.zh-CN.md)

Give each plugin a child context for its subscriptions. When you unload a plugin, dispose of its context to remove all its listeners. The app and other plugins keep receiving events.

## Guides

- [Rust](pkg/rust/README.md) (Rust 1.95+)
- [Go](pkg/go/README.md) (Go 1.27.0+)

## Contributing

Bug reports are welcome through [GitHub Issues](https://github.com/veynu/veynu-event/issues).

## License

[MITNC 1.0 (MIT + NO CLAUDE)](https://github.com/the-shop/mitnc) — see [LICENSE](LICENSE).
