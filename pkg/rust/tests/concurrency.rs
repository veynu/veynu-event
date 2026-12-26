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
use veynu_event::{Event, EventBus, Flow, action};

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
fn once_overlapping_predicates_claim_only_one_handler() {
    let bus = EventBus::new(&Context::new()).unwrap();
    let (entered, ready) = mpsc::channel();
    let (release, wait) = mpsc::channel();
    let wait = parking_lot::Mutex::new(wait);
    let timeout = Duration::from_secs(5);
    let calls = Arc::new(Count::default());
    let once = calls.clone();
    let subscription = bus
        .on(action(move |_: &Count| increment(&once))
            .filter(move |_: &Count| {
                entered.send(()).unwrap();
                wait.lock().recv_timeout(timeout).unwrap();
                true
            })
            .once())
        .unwrap();
    bus.on(increment).unwrap();
    let count = Count::default();
    thread::scope(|scope| {
        for _ in 0..WORKERS {
            scope.spawn(|| bus.emit(&count).unwrap());
        }
        for _ in 0..WORKERS {
            ready.recv_timeout(timeout).unwrap();
        }
        for _ in 0..WORKERS {
            release.send(()).unwrap();
        }
    });
    assert!(subscription.is_disposed());
    bus.emit(&count).unwrap();
    assert_eq!(calls.0.load(Relaxed), 1);
    assert_eq!(count.0.load(Relaxed), WORKERS + 1);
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

#[test]
fn flow_stop_is_local_to_one_overlapping_emission() {
    let bus = EventBus::new(&Context::new()).unwrap();
    let (entered, ready) = mpsc::channel();
    let (release, wait) = mpsc::channel();
    let wait = parking_lot::Mutex::new(wait);
    let timeout = Duration::from_secs(5);
    bus.on(move |e: &Count| {
        if e.0.load(Relaxed) == 0 {
            return Flow::Stop;
        }
        entered.send(()).unwrap();
        wait.lock().recv_timeout(timeout).unwrap();
        Flow::Continue
    })
    .unwrap();
    bus.on(increment).unwrap();
    let stopped = Count::default();
    let continuing = Count(AtomicUsize::new(1));
    thread::scope(|scope| {
        for _ in 0..WORKERS {
            scope.spawn(|| bus.emit(&continuing).unwrap());
        }
        for _ in 0..WORKERS {
            ready.recv_timeout(timeout).unwrap();
        }
        bus.emit(&stopped).unwrap();
        for _ in 0..WORKERS {
            release.send(()).unwrap();
        }
    });
    assert_eq!(stopped.0.load(Relaxed), 0);
    assert_eq!(continuing.0.load(Relaxed), WORKERS + 1);
}
