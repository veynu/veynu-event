# Veynu Event

Veynu Event delivers typed events synchronously in Rust and Go.

[English](README.md) | [简体中文](README.zh-CN.md)

In Rust, share an `Arc<EventEmitter>` and pass each plugin’s child context to `on`. Call `dispose()` on that context when the plugin unloads. In Go, share a single `*event.Emitter`, pass each plugin’s child context to `On`, and dispose of that context on unload. The app and other plugins keep receiving events.

## Guides

- [Rust](pkg/rust/README.md) (Rust 1.95+)
- [Go](pkg/go/README.md) (Go 1.27.0+)

## Contributing

Bug reports are welcome through [GitHub Issues](https://github.com/veynu/veynu-event/issues).

## License

[MITNC 1.0 (MIT + NO CLAUDE)](https://github.com/the-shop/mitnc) — see [LICENSE](LICENSE).
