package event

import (
	"fmt"
	"runtime"
	"testing"

	"github.com/veynu/veynu/pkg/go"
)

func benchHandler(v int) { runtime.KeepAlive(v) }

func benchEmitter(b *testing.B, count int) (*Emitter, veynu.Context) {
	ctx := veynu.New()
	b.Cleanup(func() { ctx.Dispose() })
	emitter := New()
	for range count {
		must(emitter.On[int](ctx, benchHandler))
	}
	return emitter, ctx
}

func BenchmarkEmit(b *testing.B) {
	for _, count := range []int{0, 1, 10, 100, 1000} {
		b.Run(fmt.Sprintf("Listeners/%d", count), func(b *testing.B) {
			emitter, _ := benchEmitter(b, count)
			benchEmit(b, emitter)
		})
	}
	for _, pass := range []bool{true, false} {
		name := "Reject"
		if pass {
			name = "Pass"
		}
		b.Run("Filter/"+name, func(b *testing.B) {
			emitter, ctx := benchEmitter(b, 0)
			must(emitter.On[int](ctx, Action(benchHandler).Filter(func(v int) bool { return (v > 0) == pass })))
			benchEmit(b, emitter)
		})
	}
	b.Run("Parallel/10", func(b *testing.B) {
		emitter, _ := benchEmitter(b, 10)
		b.ReportAllocs()
		b.ResetTimer()
		b.RunParallel(func(pb *testing.PB) {
			for pb.Next() {
				emitter.Emit(1)
			}
		})
	})
}

func benchEmit(b *testing.B, emitter *Emitter) {
	b.ReportAllocs()
	for b.Loop() {
		emitter.Emit(1)
	}
}

func BenchmarkOn(b *testing.B) {
	b.Run("Empty", func(b *testing.B) { benchSubscription(b, 0, benchHandler, false) })
	b.Run("High/100", func(b *testing.B) { benchSubscription(b, 100, Action(benchHandler).Priority(100), false) })
	b.Run("Low/100", func(b *testing.B) { benchSubscription(b, 100, Action(benchHandler).Priority(-100), false) })
}

func BenchmarkDispose(b *testing.B) { benchSubscription(b, 0, benchHandler, true) }

func benchSubscription[H handler[int]](b *testing.B, count int, h H, dispose bool) {
	emitters := make([]*Emitter, min(256, b.N))
	contexts := make([]veynu.Context, len(emitters))
	subscriptions := make([]veynu.Disposable, len(emitters))
	for i := range emitters {
		emitters[i], contexts[i] = benchEmitter(b, count)
	}
	b.ReportAllocs()
	b.StopTimer()
	b.ResetTimer()
	for remaining := b.N; remaining > 0; {
		n := min(remaining, len(emitters))
		if !dispose {
			b.StartTimer()
		}
		for i := range n {
			subscriptions[i] = must(emitters[i].On[int](contexts[i], h))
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
