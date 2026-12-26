# Veynu Event Go

按 Go 类型同步分发事件。释放组件的 Veynu 上下文时，组件注册的监听器也会一并移除。

[English](README.md) | [简体中文](README.zh-CN.md) | [项目首页](../../README.zh-CN.md)

## 安装

需要 Go 1.27.0 或更高版本。模块 v0.1.0 发布后，可在你的 Go 模块中运行以下命令。

```sh
go get github.com/veynu/veynu-event/pkg/go@v0.1.0
```

## 快速开始

父上下文的监听器会打印每次读数。温度低于或等于零时，子上下文中的插件会先打印霜冻预警。释放插件后，父上下文的监听器仍会打印读数。

将以下代码保存为你的 Go 模块中的 `example.go`。

```go
package main

import (
	"fmt"

	"github.com/veynu/veynu-event/pkg/go"
	"github.com/veynu/veynu/pkg/go"
)

type Reading struct {
	Temperature int
}

func check(err error) {
	if err != nil {
		panic(err)
	}
}

func main() {
	parent := veynu.New()
	defer func() { check(parent.Dispose()) }()

	bus, err := event.New(parent)
	check(err)
	_, err = bus.On[Reading](func(r Reading) {
		fmt.Println("Reading:", r.Temperature)
	})
	check(err)

	plugin, err := parent.Child()
	check(err)
	alerts, err := event.New(plugin)
	check(err)
	warning := event.Action(func(r Reading) {
		fmt.Println("Frost warning:", r.Temperature)
	}).Filter(func(r Reading) bool {
		return r.Temperature <= 0
	}).Priority(100)
	_, err = alerts.On[Reading](warning)
	check(err)

	check(bus.Emit(Reading{Temperature: -2}))
	check(plugin.Dispose())
	check(bus.Emit(Reading{Temperature: -3}))
}
```

在同一模块中运行示例。

```sh
go run example.go
```

预期输出

```text
Frost warning: -2
Reading: -2
Reading: -3
```

## 监听与分发

用 `bus.On[E]` 注册监听器时需显式指定事件类型。该类型必须与 `bus.Emit[E]` 推断或显式指定的类型完全一致，包括泛型的类型实参。例如，`bus.Emit[any](42)` 只会触发监听 `any` 的回调。没有匹配的监听器时，`Emit` 返回 `nil`。

`bus.On[E]` 接受 `func(E)` 或 `func(E) event.Flow`。普通处理函数正常返回或 `func(E) event.Flow` 返回 `event.Continue` 时继续分发。上例中的 `event` 包来自 `github.com/veynu/veynu-event/pkg/go`，可直接注册 `_, err = bus.On[Reading](func(Reading) event.Flow { return event.Stop })`。

返回 `event.Stop` 会跳过本次 `Emit` 中所有剩余的过滤器和处理函数，`Emit` 仍返回 `nil`。嵌套调用和后续调用不受影响。尚未执行的 `Once` 监听器仍保留订阅，返回 `event.Stop` 的一次性监听器已取消订阅。

链式调用时，`func(E)` 用 `event.Action(handler)`，`func(E) event.Flow` 用 `event.ActionFlow(handler)`。每次调用都会返回副本。过滤器按添加顺序执行，遇到第一个返回 `false` 的过滤器就跳过后续过滤器和处理函数。优先级默认为零，数值越大越先执行，优先级相同时按注册顺序执行。使用 `event.ActionFlow(handler).Filter(isAdmin).Priority(100).Once()` 时，每次注册只响应第一个通过所有过滤条件的事件。未通过过滤的事件不会消耗这次机会。系统会在调用处理函数前自动取消订阅，因此即使并发或嵌套触发事件，处理函数也最多执行一次。处理函数发生 panic 后，订阅仍保持取消状态。

每次 `Emit` 都按调用时的快照逐个执行监听器。增删监听器只影响后续调用，包括嵌套调用。过滤器或处理函数触发的 panic 会向上传播，中止本次分发。并发调用 `Emit` 时，同一回调可能同时执行多次，请自行同步对共享状态的访问。

## 作用域与清理

`event.New` 会复用可见的监听器注册表，找不到时就创建一个。`Child` 共享父上下文的作用域，`Isolate` 从空作用域开始。`Fork` 和 `Extend` 只对源作用域自身已有的注册表保留弱引用。快照不包含仅通过链接可见的注册表，也不包含之后创建的注册表。

要可靠地共享注册表，请先在父上下文创建总线，再分叉。总线、有效订阅和每个成功调用 `event.New` 的上下文都会在各自的生命周期内持有注册表，复用时也一样。如果另一方取得总线前所有持有者都已释放，快照就可能失效。

`Join` 只影响 `event.New` 调用时的查找。请先创建目标总线，再从尚无自身注册表的接收方链接目标，最后创建接收方的总线。解除链接后，已有总线仍使用原注册表。如果目标尚无注册表时接收方先创建了自己的注册表，目标之后会创建独立的注册表。此时接收方再次调用 `event.New` 会因冲突而失败，直到解除链接。要共享目标注册表，可改用新的隔离上下文作为接收方并链接目标。

每次调用 `On` 都会创建独立的订阅。要提前取消订阅，可调用返回句柄的 `Dispose`。句柄只持有弱引用，请保留对事件总线或上下文的强引用，并显式调用上下文的 `Dispose` 取消该上下文的所有订阅。

上下文失效后，`New`、`On` 和 `Emit` 都会返回 `veynu.ErrContextInactive`。可见的注册表发生冲突时，`New` 可能返回 `veynu.ErrDuplicateService`。传入 nil 处理函数或零值的 `Responder` 时，`On` 会返回错误。`Filter(nil)` 会触发 panic。

## API 文档与测试

在你的 Go 模块中运行以下命令。

```sh
go doc -all github.com/veynu/veynu-event/pkg/go
go test github.com/veynu/veynu-event/pkg/go
```

## 许可证

[MITNC 1.0 (MIT + NO CLAUDE)](https://github.com/the-shop/mitnc)，详见 [LICENSE](../../LICENSE)。
