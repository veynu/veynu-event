use std::{
    hint::black_box,
    sync::{Arc, Barrier},
    thread,
    time::Instant,
};

use criterion::{BatchSize, Criterion, Throughput, criterion_group, criterion_main};
use veynu::Context;
use veynu_event::{Event, EventEmitter, SmolStr, action};

struct Ping;

impl Event for Ping {
    fn name() -> SmolStr {
        SmolStr::new_inline("ping")
    }
}

fn handle(event: &Ping) {
    black_box(event);
}

fn emitter_with(listeners: usize) -> (Arc<EventEmitter>, Context) {
    let emitter = Arc::new(EventEmitter::default());
    let ctx = Context::new();
    for _ in 0..listeners {
        emitter.on(&ctx, handle).unwrap();
    }
    (emitter, ctx)
}

fn emit(c: &mut Criterion) {
    let mut group = c.benchmark_group("emit");
    for count in [0, 1, 10, 100, 1000] {
        let (emitter, _ctx) = emitter_with(count);
        group.bench_function(count.to_string(), |b| {
            b.iter(|| emitter.emit(black_box(&Ping)))
        });
    }
    for (name, pass) in [("filter_pass", true), ("filter_reject", false)] {
        let (emitter, ctx) = emitter_with(0);
        emitter
            .on(&ctx, action(handle).filter(move |_: &Ping| black_box(pass)))
            .unwrap();
        group.bench_function(name, |b| b.iter(|| emitter.emit(black_box(&Ping))));
    }
}

fn subscriptions(c: &mut Criterion) {
    let mut group = c.benchmark_group("subscriptions");
    let batch = BatchSize::NumIterations(64);
    group.bench_function("on", |b| {
        b.iter_batched_ref(
            || emitter_with(0),
            |(emitter, ctx)| emitter.on(ctx, handle).unwrap(),
            batch,
        )
    });
    group.bench_function("dispose", |b| {
        b.iter_batched_ref(
            || {
                let (emitter, ctx) = emitter_with(0);
                let sub = emitter.on(&ctx, handle).unwrap();
                (emitter, ctx, sub)
            },
            |(_, _, sub)| sub.dispose().unwrap(),
            batch,
        )
    });
    for (name, priority) in [("high_front_100", 100), ("low_back_100", -100)] {
        group.bench_function(name, |b| {
            b.iter_batched_ref(
                || emitter_with(100),
                |(emitter, ctx)| emitter.on(ctx, action(handle).priority(priority)).unwrap(),
                batch,
            )
        });
    }
}

fn parallel(c: &mut Criterion) {
    const WORKERS: usize = 4;
    let (emitter, _ctx) = emitter_with(10);
    let mut group = c.benchmark_group("parallel");
    group.throughput(Throughput::Elements(WORKERS as u64));
    group.bench_function("emit_10", |b| {
        b.iter_custom(|iters| {
            let barrier = Barrier::new(WORKERS + 1);
            thread::scope(|scope| {
                for _ in 0..WORKERS {
                    scope.spawn(|| {
                        barrier.wait();
                        barrier.wait();
                        for _ in 0..iters {
                            emitter.emit(black_box(&Ping));
                        }
                        barrier.wait();
                    });
                }
                barrier.wait();
                let start = Instant::now();
                barrier.wait();
                barrier.wait();
                start.elapsed()
            })
        })
    });
}

criterion_group!(benches, emit, subscriptions, parallel);
criterion_main!(benches);
