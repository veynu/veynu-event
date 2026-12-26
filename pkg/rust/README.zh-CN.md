# Veynu Event Rust

Veynu Event 在 Rust 中同步分发类型化事件。释放 Veynu 上下文时，会一并移除其中的订阅。

[English](https://github.com/veynu/veynu-event/blob/main/pkg/rust/README.md) | [简体中文](https://github.com/veynu/veynu-event/blob/main/pkg/rust/README.zh-CN.md) | [项目首页](https://github.com/veynu/veynu-event/blob/main/README.zh-CN.md)

## 安装

需要 Rust 1.95 或更高版本。`veynu-event` 0.2.0 发布后，可在你的 Cargo 二进制项目中运行以下命令。

```sh
cargo add veynu@0.5.0 veynu-event@0.2.0
```

## 用法

应用打印每次读数。插件在气温降至零度或以下时优先发出霜冻预警。卸载插件后，应用仍会打印下一次读数。

将 `src/main.rs` 的内容替换为以下代码。

```rust
use veynu::{Context, SmolStr};
use veynu_event::{Event, EventBus, action};

struct Reading {
    temperature: i32,
}

impl Event for Reading {
    fn name() -> SmolStr {
        "reading".into()
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let app = Context::new();
    let bus = EventBus::new(&app)?;
    bus.on(|r: &Reading| println!("Reading: {}", r.temperature))?;

    let plugin = app.child()?;
    EventBus::new(&plugin)?.on(
        action(|r: &Reading| println!("Frost warning: {}", r.temperature))
            .filter(|r: &Reading| r.temperature <= 0)
            .priority(100),
    )?;

    bus.emit(&Reading { temperature: -2 })?;
    plugin.dispose()?;
    bus.emit(&Reading { temperature: -3 })?;
    app.dispose()?;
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

为事件类型实现 `Event`，让 `name()` 返回固定名称。即使名称相同，不同具体类型的事件也会分开分发。

`on` 接受满足 `Fn(&E) -> R + Send + Sync + 'static` 的闭包，`R` 为 `()` 或 `Flow`。返回 `()` 或 `Flow::Continue` 时继续分发。引入 `use veynu_event::Flow;` 后，可以直接注册 `bus.on(|_: &Reading| Flow::Stop)?;`。

返回 `Flow::Stop` 会跳过本次 `emit` 中所有剩余的过滤器和处理函数，`emit` 仍返回 `Ok(())`。嵌套调用和后续调用不受影响。尚未执行的 `once` 监听器仍保留订阅，返回 `Flow::Stop` 的一次性监听器已取消订阅。

用 `action` 添加过滤条件或设置优先级。多个 `filter` 按添加顺序执行，遇到第一个 `false` 就跳过该监听器的剩余过滤条件和处理函数，继续检查下一个监听器。使用 `action(handler).filter(is_admin).once()` 时，每次注册只响应第一个通过所有过滤条件的事件。未通过过滤的事件不会消耗这次机会。系统会在调用处理函数前自动取消订阅，因此即使并发或嵌套触发事件，处理函数也最多执行一次。处理函数发生 panic 后，订阅仍保持取消状态。

优先级默认为 0，数值越大越先执行，同级按注册顺序执行。要复用监听逻辑，可以实现 `Action<E>`，定义 `handle`，并按需重写 `matches` 和 `priority`。

## 作用域与生命周期

`EventBus::new` 会复用可见的监听器注册表，找不到时就创建一个。`child` 共享父上下文的作用域，`isolate` 从空作用域开始。`fork` 和 `extend` 只对源作用域自身已有的注册表保留弱引用。快照不包含仅通过链接可见的注册表，也不包含之后创建的注册表。

要可靠地共享注册表，请先在父上下文创建总线，再分叉。总线、有效订阅和每个成功调用 `EventBus::new` 的上下文都会在各自的生命周期内持有注册表，复用时也一样。如果另一方取得总线前所有持有者都已释放，快照就可能失效。

`join` 只影响 `EventBus::new` 调用时的查找。请先创建目标总线，再从尚无自身注册表的接收方链接目标，最后创建接收方的总线。解除链接后，已有总线仍使用原注册表。如果目标尚无注册表时接收方先创建了自己的注册表，目标之后会创建独立的注册表。此时接收方再次调用 `EventBus::new` 会因冲突而失败，直到解除链接。要共享目标注册表，可改用新的隔离上下文作为接收方并链接目标。

每次调用 `on` 都会在总线所属的上下文中单独注册一个监听器。丢弃返回的 `Disposable` 不会取消订阅。要提前取消，调用该句柄的 `dispose`。显式调用 `Context::dispose` 会清理该上下文及其子上下文的订阅。

## 事件分发与错误处理

每次 `emit` 都会取得监听器快照并同步执行回调。回调中新增或取消的订阅只影响后续分发，包括嵌套调用的 `emit`。并发分发可能同时调用同一个监听器。过滤条件或处理函数触发的 panic 会向上传播并中止本次分发，总线仍可继续使用。

上下文不再活跃时，`EventBus::new`、`on` 和 `emit` 会返回 `Error::ContextInactive`。如果服务名 `veynu.event` 发生冲突，`EventBus::new` 会返回 `Error::DuplicateService`。

## 参与贡献

欢迎通过 [GitHub Issues](https://github.com/veynu/veynu-event/issues) 反馈问题。

## 许可证

[MITNC 1.0 (MIT + NO CLAUDE)](https://github.com/the-shop/mitnc)，详见 [LICENSE](https://github.com/veynu/veynu-event/blob/main/LICENSE)。
