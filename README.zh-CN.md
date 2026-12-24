# Veynu Event

Veynu Event 为 Rust 和 Go 提供同步的类型化事件，订阅随 Veynu 上下文一起清理。

[English](README.md) | [简体中文](README.zh-CN.md)

让每个插件在自己的子上下文中订阅应用事件。卸载插件时，释放它的上下文即可移除它的所有订阅，应用和其他插件仍能收到事件。

## 使用指南

- [Rust](pkg/rust/README.zh-CN.md) (Rust 1.95+)
- [Go](pkg/go/README.zh-CN.md) (Go 1.27.0+)

## 参与贡献

欢迎通过 [GitHub Issues](https://github.com/veynu/veynu-event/issues) 反馈问题。

## 许可证

[MITNC 1.0 (MIT + NO CLAUDE)](https://github.com/the-shop/mitnc)，详见 [LICENSE](LICENSE)。
