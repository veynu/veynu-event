use std::{
    sync::{
        Arc, Barrier,
        atomic::{AtomicUsize, Ordering::Relaxed},
        mpsc,
    },
    thread,
    time::Duration,
};

use parking_lot::Mutex;
use veynu::Context;
use veynu_event::{Event, EventEmitter, Flow, SmolStr, action};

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
fn simultaneous_registration_emission_and_disposal() {
    let contexts = [(); WORKERS].map(|_| Context::new());
    let emitter = Arc::new(EventEmitter::default());
    let emitters = simultaneous(|_| Arc::clone(&emitter));
    let subscriptions = simultaneous(|i| emitters[i].on(&contexts[i], increment).unwrap());
    let count = Count::default();
    simultaneous(|i| emitters[i].emit(&count));
    assert_eq!(count.0.load(Relaxed), WORKERS * WORKERS);
    simultaneous(|i| subscriptions[i].dispose().unwrap());
    emitters[0].emit(&count);
    assert_eq!(count.0.load(Relaxed), WORKERS * WORKERS);
}

#[test]
fn once_overlapping_predicates_claim_only_one_handler() {
    let ctx = Context::new();
    let emitter = Arc::new(EventEmitter::default());
    let (entered, ready) = mpsc::channel();
    let (release, wait) = mpsc::channel();
    let wait = Mutex::new(wait);
    let timeout = Duration::from_secs(5);
    let calls = Arc::new(Count::default());
    let once = Arc::clone(&calls);
    emitter
        .on(
            &ctx,
            action(move |_: &Count| increment(&once))
                .filter(move |_: &Count| {
                    entered.send(()).unwrap();
                    wait.lock().recv_timeout(timeout).unwrap();
                    true
                })
                .once(),
        )
        .unwrap();
    emitter.on(&ctx, increment).unwrap();
    let count = Count::default();
    thread::scope(|scope| {
        for _ in 0..WORKERS {
            scope.spawn(|| emitter.emit(&count));
        }
        for _ in 0..WORKERS {
            ready.recv_timeout(timeout).unwrap();
        }
        for _ in 0..WORKERS {
            release.send(()).unwrap();
        }
    });
    assert_eq!(calls.0.load(Relaxed), 1);
    assert_eq!(count.0.load(Relaxed), WORKERS);
    emitter.emit(&count);
    assert_eq!(calls.0.load(Relaxed), 1);
    assert_eq!(count.0.load(Relaxed), WORKERS + 1);
}

#[test]
fn blocked_callback_allows_concurrent_registration_disposal_and_emit() {
    let ctx = Context::new();
    let emitter = Arc::new(EventEmitter::default());
    let (started, ready) = mpsc::channel();
    let (release, wait) = mpsc::channel();
    let wait = Mutex::new(wait);
    let timeout = Duration::from_secs(5);
    let blocker = emitter
        .on(&ctx, move |_: &Count| {
            started.send(()).unwrap();
            wait.lock().recv_timeout(timeout).unwrap();
        })
        .unwrap();
    let old = emitter.on(&ctx, increment).unwrap();
    let count = Arc::new(Count::default());
    let worker = Arc::clone(&emitter);
    let event = Arc::clone(&count);
    let handle = thread::spawn(move || worker.emit(event.as_ref()));
    ready.recv_timeout(timeout).unwrap();
    blocker.dispose().unwrap();
    old.dispose().unwrap();
    // The blocked emission still holds both listeners in its snapshot.
    emitter
        .on(&ctx, |e: &Count| {
            e.0.fetch_add(10, Relaxed);
        })
        .unwrap();
    emitter.emit(count.as_ref());
    assert_eq!(count.0.load(Relaxed), 10);
    release.send(()).unwrap();
    handle.join().unwrap();
    assert_eq!(count.0.load(Relaxed), 11);
}

#[test]
fn flow_stop_is_local_to_one_overlapping_emission() {
    let ctx = Context::new();
    let emitter = Arc::new(EventEmitter::default());
    let (entered, ready) = mpsc::channel();
    let (release, wait) = mpsc::channel();
    let wait = Mutex::new(wait);
    let timeout = Duration::from_secs(5);
    emitter
        .on(&ctx, move |e: &Count| {
            if e.0.load(Relaxed) == 0 {
                return Flow::Stop;
            }
            entered.send(()).unwrap();
            wait.lock().recv_timeout(timeout).unwrap();
            Flow::Continue
        })
        .unwrap();
    emitter.on(&ctx, increment).unwrap();
    let stopped = Count::default();
    let continuing = Count(AtomicUsize::new(1));
    thread::scope(|scope| {
        for _ in 0..WORKERS {
            scope.spawn(|| emitter.emit(&continuing));
        }
        for _ in 0..WORKERS {
            ready.recv_timeout(timeout).unwrap();
        }
        emitter.emit(&stopped);
        for _ in 0..WORKERS {
            release.send(()).unwrap();
        }
    });
    assert_eq!(stopped.0.load(Relaxed), 0);
    assert_eq!(continuing.0.load(Relaxed), WORKERS + 1);
}
