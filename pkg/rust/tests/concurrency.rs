use std::{
    sync::{
        Arc, Barrier,
        atomic::{AtomicUsize, Ordering::Relaxed},
        mpsc,
    },
    thread,
    time::Duration,
};

use veynu::{Context, SmolStr};
use veynu_event::{Event, EventBus};

#[derive(Default)]
struct Count(AtomicUsize);

impl Event for Count {
    fn name() -> SmolStr {
        "count".into()
    }
}

fn increment(count: &Count) {
    count.0.fetch_add(1, Relaxed);
}

const WORKERS: usize = 8;

fn simultaneous<T: Send>(operation: impl Fn(usize) -> T + Sync) -> Vec<T> {
    let start = Barrier::new(WORKERS);
    thread::scope(|scope| {
        let handles: Vec<_> = (0..WORKERS)
            .map(|i| {
                scope.spawn({
                    let start = &start;
                    let operation = &operation;
                    move || {
                        start.wait();
                        operation(i)
                    }
                })
            })
            .collect();
        handles
            .into_iter()
            .map(|handle| handle.join().unwrap())
            .collect()
    })
}

#[test]
fn simultaneous_initialization_registration_emission_and_disposal() {
    let ctx = Context::new();
    let buses = simultaneous(|_| EventBus::new(&ctx).unwrap());
    let subscriptions = simultaneous(|i| buses[i].on(increment).unwrap());
    let count = Count::default();
    simultaneous(|i| buses[i].emit(&count).unwrap());
    assert_eq!(count.0.load(Relaxed), WORKERS * WORKERS);
    simultaneous(|i| subscriptions[i].dispose().unwrap());
    buses[0].emit(&count).unwrap();
    assert_eq!(count.0.load(Relaxed), WORKERS * WORKERS);
}

#[test]
fn blocked_callback_allows_concurrent_registration_disposal_and_emit() {
    let bus = EventBus::new(&Context::new()).unwrap();
    let (started, ready) = mpsc::channel();
    let (release, wait) = mpsc::channel();
    let wait = parking_lot::Mutex::new(wait);
    let timeout = Duration::from_secs(5);
    let blocker = bus
        .on(move |_: &Count| {
            started.send(()).unwrap();
            wait.lock().recv_timeout(timeout).unwrap();
        })
        .unwrap();
    let old = bus.on(increment).unwrap();
    let count = Arc::new(Count::default());
    let emitter = bus.clone();
    let event = count.clone();
    let handle = thread::spawn(move || emitter.emit(event.as_ref()).unwrap());
    ready.recv_timeout(timeout).unwrap();
    blocker.dispose().unwrap();
    old.dispose().unwrap();
    bus.on(|e: &Count| {
        e.0.fetch_add(10, Relaxed);
    })
    .unwrap();
    bus.emit(count.as_ref()).unwrap();
    assert_eq!(count.0.load(Relaxed), 10);
    release.send(()).unwrap();
    handle.join().unwrap();
    assert_eq!(count.0.load(Relaxed), 11);
}
