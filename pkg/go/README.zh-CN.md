# Veynu Event Go

按 Go 类型同步分发事件。释放组件的 Veynu 上下文时，组件注册的监听器也会一并移除。

[English](README.md) | [简体中文](README.zh-CN.md) | [项目首页](../../README.zh-CN.md)

## 安装

需要 Go 1.27.0 或更高版本。在你的 Go 模块中运行以下命令。

```sh
go get github.com/veynu/veynu-event/pkg/go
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

	emitter := event.New()
	_, err := emitter.On[Reading](parent, func(r Reading) {
		fmt.Println("Reading:", r.Temperature)
	})
	check(err)

	plugin, err := parent.Child()
	check(err)
	warning := event.Action(func(r Reading) {
		fmt.Println("Frost warning:", r.Temperature)
	}).Filter(func(r Reading) bool {
		return r.Temperature <= 0
	}).Priority(100)
	_, err = emitter.On[Reading](plugin, warning)
	check(err)

	emitter.Emit(Reading{Temperature: -2})
	check(plugin.Dispose())
	emitter.Emit(Reading{Temperature: -3})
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

`emitter.On[E]` 指定的类型必须与 `emitter.Emit[E]` 推断或显式指定的静态类型完全一致，包括泛型的类型实参。类型别名与原类型相同。`emitter.Emit[any](42)` 和 `emitter.Emit[any](nil)` 都只会触发监听 `any` 的回调。`Emit` 没有返回值。

`emitter.On[E]` 接受所属上下文和 `func(E)` 或 `func(E) event.Flow`。普通处理函数正常返回或 `func(E) event.Flow` 返回 `event.Continue` 时继续分发。上例中的 `event` 包来自 `github.com/veynu/veynu-event/pkg/go`，可直接注册 `_, err = emitter.On[Reading](parent, func(Reading) event.Flow { return event.Stop })`。

返回 `event.Stop` 会跳过本次 `Emit` 中所有剩余的过滤器和处理函数。嵌套调用和后续调用不受影响。尚未执行的 `Once` 监听器仍保留订阅，返回 `event.Stop` 的一次性监听器已取消订阅。

链式调用时，`func(E)` 用 `event.Action(handler)`，`func(E) event.Flow` 用 `event.ActionFlow(handler)`。每次调用都会返回副本。过滤器按添加顺序执行，遇到第一个返回 `false` 的过滤器就跳过后续过滤器和处理函数。优先级默认为零，数值越大越先执行，优先级相同时按注册顺序执行。使用 `event.ActionFlow(handler).Filter(isAdmin).Priority(100).Once()` 时，每次注册只响应第一个通过所有过滤条件的事件。未通过过滤的事件不会消耗这次机会。系统会在调用处理函数前自动取消订阅，因此即使并发或嵌套触发事件，处理函数也最多执行一次。处理函数发生 panic 后，订阅仍保持取消状态。

每次 `Emit` 都按调用时的快照逐个执行监听器。增删监听器只影响后续调用，包括嵌套调用。过滤器或处理函数触发的 panic 会向上传播，中止本次分发。并发调用 `Emit` 时，同一回调可能同时执行多次，请自行同步对共享状态的访问。

## 共享与清理

`event.New()` 返回 `*event.Emitter`，`event.Emitter` 的零值也可直接使用。要共享事件，请传递同一个指针。发射器独立于服务注册表，关联服务作用域不会合并监听器。

保留发射器和各订阅所属的 `veynu.Context`。`emitter.On[E](ctx, handler)` 返回 `(veynu.Disposable, error)`。调用返回句柄的 `Dispose` 可单独取消该订阅。卸载插件时，显式调用 `plugin.Dispose()` 取消该插件的所有订阅。

上下文失效后，`On` 返回 `veynu.ErrContextInactive`。传入 nil 处理函数或零值的 `Responder` 时，`On` 会返回错误。`Filter(nil)` 会触发 panic。

## API 文档与测试

在你的 Go 模块中运行以下命令。

```sh
go doc -all github.com/veynu/veynu-event/pkg/go
go test github.com/veynu/veynu-event/pkg/go
```

## 许可证

[MITNC 1.0 (MIT + NO CLAUDE)](https://github.com/the-shop/mitnc)，详见 [LICENSE](../../LICENSE)。
