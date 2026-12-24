use std::{hint::black_box, sync::Barrier, thread, time::Instant};

use criterion::{BatchSize, Criterion, Throughput, criterion_group, criterion_main};
use veynu::{Context, SmolStr};
use veynu_event::{Event, EventBus, action};

struct Ping;

impl Event for Ping {
    fn name() -> SmolStr {
        SmolStr::new_inline("ping")
    }
}

fn handle(event: &Ping) {
    black_box(event);
}

fn bus_with(listeners: usize) -> EventBus {
    let bus = EventBus::new(&Context::new()).expect("bus");
    for _ in 0..listeners {
        bus.on(handle).expect("on");
    }
    bus
}

fn emit(c: &mut Criterion) {
    let mut group = c.benchmark_group("emit");
    for count in [0, 1, 10, 100, 1000] {
        let bus = bus_with(count);
        group.bench_function(count.to_string(), |b| {
            b.iter(|| bus.emit(black_box(&Ping)).expect("emit"))
        });
    }
    for (name, pass) in [("filter_pass", true), ("filter_reject", false)] {
        let bus = bus_with(0);
        bus.on(action(handle).filter(move |_: &Ping| black_box(pass)))
            .expect("on");
        group.bench_function(name, |b| {
            b.iter(|| bus.emit(black_box(&Ping)).expect("emit"))
        });
    }
}

fn subscriptions(c: &mut Criterion) {
    let mut group = c.benchmark_group("subscriptions");
    let batch = BatchSize::NumIterations(64);
    group.bench_function("on", |b| {
        b.iter_batched_ref(|| bus_with(0), |bus| bus.on(handle).expect("on"), batch)
    });
    group.bench_function("dispose", |b| {
        b.iter_batched_ref(
            || {
                let bus = bus_with(0);
                let sub = bus.on(handle).expect("on");
                (bus, sub)
            },
            |(_, sub)| sub.dispose().expect("dispose"),
            batch,
        )
    });
    for (name, priority) in [("high_front_100", 100), ("low_back_100", -100)] {
        group.bench_function(name, |b| {
            b.iter_batched_ref(
                || bus_with(100),
                |bus| bus.on(action(handle).priority(priority)).expect("on"),
                batch,
            )
        });
    }
}

fn parallel(c: &mut Criterion) {
    const WORKERS: usize = 4;
    let bus = bus_with(10);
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
                            bus.emit(black_box(&Ping)).expect("emit");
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
