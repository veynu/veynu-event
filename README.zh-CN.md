# Veynu Event

Veynu Event 在 Rust 和 Go 中同步分发类型化事件。

[English](README.md) | [简体中文](README.zh-CN.md)

在 Rust 中，应用和插件共享 `Arc<EventEmitter>`。为每个插件创建子上下文，注册时将它传给 `on`，卸载时调用 `dispose()` 取消该插件的订阅。在 Go 中，共享同一个 `*event.Emitter`，注册时将各插件的子上下文传给 `On`，卸载时释放该上下文。应用和其他插件仍能收到事件。

## 使用指南

- [Rust](pkg/rust/README.zh-CN.md) (Rust 1.95+)
- [Go](pkg/go/README.zh-CN.md) (Go 1.27.0+)

## 参与贡献

欢迎通过 [GitHub Issues](https://github.com/veynu/veynu-event/issues) 反馈问题。

## 许可证

[MITNC 1.0 (MIT + NO CLAUDE)](https://github.com/the-shop/mitnc)，详见 [LICENSE](LICENSE)。
