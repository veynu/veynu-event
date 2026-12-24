package event

import (
	"fmt"
	"runtime"
	"testing"

	"github.com/veynu/veynu/pkg/go"
)

func benchHandler(v int) { runtime.KeepAlive(v) }

func benchBus(b *testing.B, count int) Bus {
	ctx := veynu.New()
	b.Cleanup(func() { ctx.Dispose() })
	bus := must(New(ctx))
	for range count {
		must(bus.On[int](benchHandler))
	}
	return bus
}

func BenchmarkEmit(b *testing.B) {
	for _, count := range []int{0, 1, 10, 100, 1000} {
		b.Run(fmt.Sprintf("Listeners/%d", count), func(b *testing.B) {
			benchEmit(b, benchBus(b, count))
		})
	}
	for _, pass := range []bool{true, false} {
		name := "Reject"
		if pass {
			name = "Pass"
		}
		b.Run("Filter/"+name, func(b *testing.B) {
			bus := benchBus(b, 0)
			must(bus.On[int](Action(benchHandler).Filter(func(v int) bool { return (v > 0) == pass })))
			benchEmit(b, bus)
		})
	}
	b.Run("Parallel/10", func(b *testing.B) {
		bus := benchBus(b, 10)
		b.ReportAllocs()
		b.ResetTimer()
		b.RunParallel(func(pb *testing.PB) {
			for pb.Next() {
				if err := bus.Emit(1); err != nil {
					b.Error(err)
					return
				}
			}
		})
	})
}

func benchEmit(b *testing.B, bus Bus) {
	b.ReportAllocs()
	for b.Loop() {
		if err := bus.Emit(1); err != nil {
			b.Fatal(err)
		}
	}
}

func BenchmarkOn(b *testing.B) {
	b.Run("Empty", func(b *testing.B) { benchSubscription(b, 0, benchHandler, false) })
	b.Run("High/100", func(b *testing.B) { benchSubscription(b, 100, Action(benchHandler).Priority(100), false) })
	b.Run("Low/100", func(b *testing.B) { benchSubscription(b, 100, Action(benchHandler).Priority(-100), false) })
}

func BenchmarkDispose(b *testing.B) { benchSubscription(b, 0, benchHandler, true) }

func benchSubscription[H handler[int]](b *testing.B, count int, h H, dispose bool) {
	buses := make([]Bus, min(256, b.N))
	subscriptions := make([]veynu.Disposable, len(buses))
	for i := range buses {
		buses[i] = benchBus(b, count)
	}
	b.ReportAllocs()
	b.StopTimer()
	b.ResetTimer()
	for remaining := b.N; remaining > 0; {
		n := min(remaining, len(buses))
		if !dispose {
			b.StartTimer()
		}
		for i := range n {
			subscriptions[i] = must(buses[i].On[int](h))
		}
		if dispose {
			b.StartTimer()
		} else {
			b.StopTimer()
		}
		for _, sub := range subscriptions[:n] {
			if err := sub.Dispose(); err != nil {
				b.Fatal(err)
			}
		}
		if dispose {
			b.StopTimer()
		}
		remaining -= n
	}
}
