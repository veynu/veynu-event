# Veynu Event Rust

Veynu Event 在 Rust 中同步分发类型化事件。应用和插件可以共享同一个 `EventEmitter`。

[English](https://github.com/veynu/veynu-event/blob/main/pkg/rust/README.md) | [简体中文](https://github.com/veynu/veynu-event/blob/main/pkg/rust/README.zh-CN.md) | [项目首页](https://github.com/veynu/veynu-event/blob/main/README.zh-CN.md)

## 安装

需要 Rust 1.95 或更高版本。

```sh
cargo add veynu veynu-event
```

## 用法

应用打印每次读数。插件在气温降至零度或以下时优先发出霜冻预警。卸载插件后，应用仍会打印下一次读数。

将 `src/main.rs` 的内容替换为以下代码。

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

运行 `cargo run --quiet` 查看输出。

```text
Frost warning: -2
Reading: -2
Reading: -3
```

## 事件与监听器

为每种事件载荷类型实现 `Event`。`EventEmitter` 根据 `Event::name()` 返回的固定名称选择监听器，只有载荷的具体类型也匹配时才会调用监听器。

`on` 接受满足 `Fn(&E) -> R + Send + Sync + 'static` 的闭包，`R` 为 `()` 或 `Flow`。返回 `()` 或 `Flow::Continue` 时继续分发。引入 `use veynu_event::Flow;` 后，可以直接注册 `emitter.on(&ctx, |_: &Reading| Flow::Stop)?;`。

返回 `Flow::Stop` 会跳过本次 `emit` 中所有剩余的过滤器和处理函数。嵌套调用和后续调用不受影响。尚未执行的 `once` 监听器仍保留订阅，返回 `Flow::Stop` 的一次性监听器已取消订阅。

用 `action` 添加过滤条件或设置优先级。多个 `filter` 按添加顺序执行，遇到第一个 `false` 就跳过该监听器的剩余过滤条件和处理函数，继续检查下一个监听器。使用 `action(handler).filter(is_admin).once()` 时，每次注册只响应第一个通过所有过滤条件的事件。未通过过滤的事件不会消耗这次机会。系统会在调用处理函数前自动取消订阅，因此即使并发或嵌套触发事件，处理函数也最多执行一次。处理函数发生 panic 后，订阅仍保持取消状态。

优先级默认为 0，数值越大越先执行，同级按注册顺序执行。要复用监听逻辑，可以实现 `Action<E>`，让 `handle` 返回 `Flow`，并按需重写 `matches` 和 `priority`。

## 共享与订阅生命周期

用 `Arc::clone(&emitter)` 共享同一个 `EventEmitter`。不同上下文可以在同一个发射器上注册监听器。调用 `ctx.dispose()?` 会取消该上下文及其子上下文的所有订阅。释放子上下文不会影响父上下文或其他分支的订阅。

`on` 返回 `veynu::Result<veynu::Disposable>`。丢弃句柄不会取消订阅，清理回调也不会延长发射器的生命周期。要提前取消单个订阅，可以用 `let handle = emitter.on::<Reading, _>(&ctx, handler)?;` 显式指定事件类型并保存句柄，再调用 `handle.dispose()?`。

## 事件分发

每次 `emit` 都会取得监听器快照并同步执行回调。回调中新增或取消的订阅只影响后续分发，包括嵌套调用的 `emit`。并发分发可能同时调用同一个监听器。过滤条件或处理函数触发的 panic 会向上传播并中止本次分发，`EventEmitter` 仍可继续使用。

## 参与贡献

欢迎通过 [GitHub Issues](https://github.com/veynu/veynu-event/issues) 反馈问题。

## 许可证

[MITNC 1.0 (MIT + NO CLAUDE)](https://github.com/the-shop/mitnc)，详见 [LICENSE](https://github.com/veynu/veynu-event/blob/main/LICENSE)。
