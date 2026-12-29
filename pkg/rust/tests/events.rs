use std::{
    panic::{AssertUnwindSafe, catch_unwind},
    sync::Arc,
};

use parking_lot::Mutex;
use veynu::Context;
use veynu_event::{Action, Event, EventEmitter, Flow, SmolStr, action};

#[derive(Default)]
struct Trace(Mutex<Vec<&'static str>>);

impl Event for Trace {
    fn name() -> SmolStr {
        "trace".into()
    }
}

impl Trace {
    fn push(&self, label: &'static str) {
        self.0.lock().push(label);
    }
}

fn record(event: &Trace) {
    event.push("plain");
}

#[test]
fn filtered_once_runs_in_registration_order() {
    let ctx = Context::new();
    let emitter = Arc::new(EventEmitter::default());
    emitter
        .on(
            &ctx,
            action(|e: &Trace| e.push("once"))
                .filter(|e: &Trace| {
                    e.push("filter");
                    true
                })
                .once(),
        )
        .unwrap();
    emitter.on(&ctx, record).unwrap();
    let trace = Trace::default();
    emitter.emit(&trace);
    emitter.emit(&trace);
    assert_eq!(*trace.0.lock(), ["filter", "once", "plain", "plain"]);
}

#[test]
fn dropping_a_disposable_keeps_the_listener_without_pinning_the_emitter() {
    let ctx = Context::new();
    let emitter = Arc::new(EventEmitter::default());
    let weak = Arc::downgrade(&emitter);
    drop(emitter.on(&ctx, record).unwrap());

    let trace = Trace::default();
    emitter.emit(&trace);
    assert_eq!(*trace.0.lock(), ["plain"]);
    let handle = emitter.on(&ctx, record).unwrap();
    drop(emitter);
    assert!(weak.upgrade().is_none());
    handle.dispose().unwrap();
    ctx.dispose().unwrap();
}

#[test]
fn same_name_routes_by_concrete_type() {
    struct Other(Trace);

    impl Event for Other {
        fn name() -> SmolStr {
            Trace::name()
        }
    }

    let ctx = Context::new();
    let emitter = Arc::new(EventEmitter::default());
    let trace = Trace::default();
    emitter.emit(&trace);
    emitter.on(&ctx, record).unwrap();
    let label = "captured";
    emitter.on(&ctx, move |e: &Trace| e.push(label)).unwrap();
    emitter
        .on(
            &ctx,
            action(|e: &Other| {
                e.0.push("other");
                Flow::Stop
            })
            .filter(|e: &Other| {
                e.0.push("filter");
                true
            })
            .once()
            .priority(100),
        )
        .unwrap();
    let fallback = emitter.on(&ctx, |e: &Other| e.0.push("fallback")).unwrap();
    emitter.emit(&trace);
    assert_eq!(*trace.0.lock(), ["plain", "captured"]);
    let other = Other(trace);
    emitter.emit(&other);
    assert_eq!(*other.0.0.lock(), ["plain", "captured", "filter", "other"]);
    emitter.emit(&other);
    assert_eq!(
        *other.0.0.lock(),
        ["plain", "captured", "filter", "other", "fallback"]
    );
    fallback.dispose().unwrap();
    emitter.emit(&other);
    assert_eq!(
        *other.0.0.lock(),
        ["plain", "captured", "filter", "other", "fallback"]
    );
}

#[test]
fn filters_run_in_order_until_rejection() {
    let ctx = Context::new();
    let emitter = Arc::new(EventEmitter::default());
    for (first, second) in [(false, true), (true, false), (true, true)] {
        emitter
            .on(
                &ctx,
                action(record)
                    .filter(move |e: &Trace| {
                        e.push("first");
                        first
                    })
                    .filter(move |e: &Trace| {
                        e.push("second");
                        second
                    }),
            )
            .unwrap();
    }
    let trace = Trace::default();
    emitter.emit(&trace);
    assert_eq!(
        *trace.0.lock(),
        ["first", "first", "second", "first", "second", "plain"]
    );
}

#[test]
fn priorities_descend_and_ties_keep_registration_order() {
    struct Custom(bool);
    impl Action<Trace> for Custom {
        fn priority(&self) -> i32 {
            100
        }
        fn matches(&self, _: &Trace) -> bool {
            self.0
        }
        fn handle(&self, e: &Trace) -> Flow {
            e.push("custom");
            Flow::Continue
        }
    }
    let ctx = Context::new();
    let emitter = Arc::new(EventEmitter::default());
    emitter
        .on(&ctx, action(|e: &Trace| e.push("low")).priority(-100))
        .unwrap();
    emitter.on(&ctx, record).unwrap();
    emitter.on(&ctx, Custom(true)).unwrap();
    emitter.on(&ctx, Custom(false)).unwrap();
    emitter
        .on(&ctx, action(|e: &Trace| e.push("normal")).priority(0))
        .unwrap();
    emitter
        .on(&ctx, action(|e: &Trace| e.push("high")).priority(100))
        .unwrap();
    let trace = Trace::default();
    emitter.emit(&trace);
    assert_eq!(
        *trace.0.lock(),
        ["custom", "high", "plain", "normal", "low"]
    );
}

#[test]
fn once_waits_for_a_match_and_unsubscribes_before_recursive_emit() {
    let ctx = Context::new();
    let emitter = Arc::new(EventEmitter::default());
    emitter.on(&ctx, record).unwrap();
    let nested = Arc::downgrade(&emitter);
    emitter
        .on(
            &ctx,
            action(move |e: &Trace| {
                e.push("once");
                nested.upgrade().unwrap().emit(e);
            })
            .once()
            .filter(|e: &Trace| !e.0.lock().is_empty())
            .priority(10),
        )
        .unwrap();
    let trace = Trace::default();
    emitter.emit(&trace);
    assert_eq!(*trace.0.lock(), ["plain"]);
    emitter.emit(&trace);
    assert_eq!(*trace.0.lock(), ["plain", "once", "plain", "plain"]);
    emitter.emit(&trace);
    assert_eq!(
        *trace.0.lock(),
        ["plain", "once", "plain", "plain", "plain"]
    );
}

#[test]
fn once_nested_match_skips_the_outer_snapshot_filter() {
    let ctx = Context::new();
    let emitter = Arc::new(EventEmitter::default());
    emitter.on(&ctx, record).unwrap();
    emitter
        .on(
            &ctx,
            action(|e: &Trace| e.push("once"))
                .priority(10)
                .filter(|e: &Trace| {
                    e.push("filter");
                    true
                })
                .once(),
        )
        .unwrap();
    let nested = Arc::downgrade(&emitter);
    emitter
        .on(
            &ctx,
            action(move |e: &Trace| {
                if e.0.lock().is_empty() {
                    e.push("outer");
                    nested.upgrade().unwrap().emit(e);
                }
            })
            .priority(20),
        )
        .unwrap();
    let trace = Trace::default();
    emitter.emit(&trace);
    assert_eq!(
        *trace.0.lock(),
        ["outer", "filter", "once", "plain", "plain"]
    );
}

#[test]
fn once_registrations_are_independent_and_can_be_cancelled_before_matching() {
    let ctx = Context::new();
    let emitter = Arc::new(EventEmitter::default());
    emitter.on(&ctx, action(record).once()).unwrap();
    emitter.on(&ctx, action(record).once()).unwrap();
    let cancelled = emitter
        .on(&ctx, action(|e: &Trace| e.push("cancelled")).once())
        .unwrap();
    cancelled.dispose().unwrap();
    let trace = Trace::default();
    emitter.emit(&trace);
    assert_eq!(*trace.0.lock(), ["plain", "plain"]);
    emitter.emit(&trace);
    assert_eq!(*trace.0.lock(), ["plain", "plain"]);
}

#[test]
fn once_releases_captures_while_the_handle_is_kept() {
    let ctx = Context::new();
    let emitter = Arc::new(EventEmitter::default());
    let trace = Arc::new(Trace::default());
    let captured = Arc::clone(&trace);
    let handle = emitter
        .on(&ctx, action(move |_: &Trace| captured.push("once")).once())
        .unwrap();

    emitter.emit(trace.as_ref());
    assert_eq!(*trace.0.lock(), ["once"]);
    assert_eq!(Arc::strong_count(&trace), 1);
    drop(handle);
}

#[test]
fn once_survives_filter_panic_but_is_consumed_by_handler_panic() {
    let ctx = Context::new();
    let emitter = Arc::new(EventEmitter::default());
    emitter
        .on(
            &ctx,
            action(|_: &Trace| -> () { panic!("handler") })
                .filter(|e: &Trace| {
                    if e.0.lock().is_empty() {
                        e.push("filter");
                        panic!("filter");
                    }
                    true
                })
                .once(),
        )
        .unwrap();
    emitter.on(&ctx, record).unwrap();
    let trace = Trace::default();
    for expected in ["filter", "handler"] {
        let error = catch_unwind(AssertUnwindSafe(|| emitter.emit(&trace))).unwrap_err();
        assert_eq!(error.downcast_ref::<&str>(), Some(&expected));
        assert_eq!(*trace.0.lock(), ["filter"]);
    }
    emitter.emit(&trace);
    assert_eq!(*trace.0.lock(), ["filter", "plain"]);
}

#[test]
fn disposing_one_listener_keeps_identical_registrations() {
    let ctx = Context::new();
    let emitter = Arc::new(EventEmitter::default());
    let first = emitter.on(&ctx, record).unwrap();
    let second = emitter.on(&ctx, record).unwrap();
    let trace = Trace::default();
    emitter.emit(&trace);
    assert_eq!(*trace.0.lock(), ["plain", "plain"]);
    first.dispose().unwrap();
    emitter.emit(&trace);
    second.dispose().unwrap();
    emitter.emit(&trace);
    assert_eq!(*trace.0.lock(), ["plain"; 3]);
}

#[test]
fn nested_emit_sees_changes_while_outer_emit_keeps_snapshot() {
    let ctx = Context::new();
    let emitter = Arc::new(EventEmitter::default());
    let record_label = |label| move |e: &Trace| e.push(label);
    let listener = emitter.on(&ctx, record_label("plain")).unwrap();
    let owner = ctx.clone();
    let nested = Arc::downgrade(&emitter);
    emitter
        .on(
            &ctx,
            action(move |e: &Trace| {
                if e.0.lock().is_empty() {
                    e.push("outer");
                    listener.dispose().unwrap();
                    let nested = nested.upgrade().unwrap();
                    nested.on(&owner, record_label("new")).unwrap();
                    nested.emit(e);
                } else {
                    e.push("nested");
                }
            })
            .priority(100),
        )
        .unwrap();
    let trace = Trace::default();
    emitter.emit(&trace);
    assert_eq!(*trace.0.lock(), ["outer", "nested", "new", "plain"]);
    ctx.dispose().unwrap();
}

#[test]
fn panic_aborts_dispatch_and_emitter_remains_usable() {
    let ctx = Context::new();
    let emitter = Arc::new(EventEmitter::default());
    let bad = emitter
        .on(&ctx, |_: &Trace| -> () { panic!("listener") })
        .unwrap();
    emitter.on(&ctx, record).unwrap();
    let trace = Trace::default();
    let error = catch_unwind(AssertUnwindSafe(|| emitter.emit(&trace))).unwrap_err();
    assert_eq!(error.downcast_ref::<&str>(), Some(&"listener"));
    assert!(trace.0.lock().is_empty());
    bad.dispose().unwrap();
    emitter.emit(&trace);
    assert_eq!(*trace.0.lock(), ["plain"]);
}

#[test]
fn disposing_the_first_listener_keeps_other_listeners() {
    let ctx = Context::new();
    let emitter = Arc::new(EventEmitter::default());
    let first = emitter.on(&ctx, |e: &Trace| e.push("first")).unwrap();
    emitter.on(&ctx, record).unwrap();
    first.dispose().unwrap();
    let fresh = Arc::clone(&emitter);
    let trace = Trace::default();
    fresh.emit(&trace);
    assert_eq!(*trace.0.lock(), ["plain"]);
    fresh.on(&ctx, |e: &Trace| e.push("fresh")).unwrap();
    emitter.emit(&trace);
    assert_eq!(*trace.0.lock(), ["plain", "plain", "fresh"]);
}

#[test]
fn subscriptions_survive_dropping_the_registering_handle() {
    let ctx = Context::new();
    let emitter = Arc::new(EventEmitter::default());
    let existing = Arc::clone(&emitter);
    emitter.on(&ctx, record).unwrap();
    drop(emitter);
    let fresh = Arc::clone(&existing);
    fresh.on(&ctx, |e: &Trace| e.push("fresh")).unwrap();
    for handle in [fresh, existing] {
        let trace = Trace::default();
        handle.emit(&trace);
        assert_eq!(*trace.0.lock(), ["plain", "fresh"]);
    }
}

#[test]
fn disposing_a_child_keeps_parent_listeners_on_cloned_emitters() {
    let ctx = Context::new();
    let emitter = Arc::new(EventEmitter::default());
    let left = Arc::clone(&emitter);
    let right = Arc::clone(&emitter);
    let child = ctx.child().unwrap();
    left.on(&child, record).unwrap();
    right.on(&ctx, |e: &Trace| e.push("right")).unwrap();
    let trace = Trace::default();
    right.emit(&trace);
    child.dispose().unwrap();
    assert!(left.on(&child, record).is_err());
    emitter.emit(&trace);
    assert_eq!(*trace.0.lock(), ["plain", "right", "right"]);
}

#[test]
fn clones_share_listeners_while_separate_emitters_start_empty() {
    let ctx = Context::new();
    let emitter = Arc::new(EventEmitter::default());
    let early = Arc::new(EventEmitter::default());
    let left = Arc::clone(&emitter);
    emitter.on(&ctx, record).unwrap();
    let right = Arc::clone(&emitter);
    left.on(&ctx, |e: &Trace| e.push("left")).unwrap();
    right.on(&ctx, |e: &Trace| e.push("right")).unwrap();
    for handle in [emitter, left, right] {
        let trace = Trace::default();
        handle.emit(&trace);
        assert_eq!(*trace.0.lock(), ["plain", "left", "right"]);
    }
    for independent in [early, Arc::new(EventEmitter::default())] {
        let trace = Trace::default();
        independent.emit(&trace);
        assert!(trace.0.lock().is_empty());
    }
}

#[test]
fn flow_stops_before_later_filters_and_handlers() {
    assert_eq!(Flow::default(), Flow::Continue);
    let ctx = Context::new();
    let emitter = Arc::new(EventEmitter::default());
    emitter.on(&ctx, record).unwrap();
    emitter
        .on(&ctx, |e: &Trace| {
            if e.0.lock().len() == 1 {
                Flow::Stop
            } else {
                Flow::Continue
            }
        })
        .unwrap();
    emitter
        .on(
            &ctx,
            action(|e: &Trace| e.push("handler")).filter(|e: &Trace| {
                e.push("filter");
                true
            }),
        )
        .unwrap();
    let trace = Trace::default();
    emitter.emit(&trace);
    assert_eq!(*trace.0.lock(), ["plain"]);
    emitter.emit(&trace);
    assert_eq!(*trace.0.lock(), ["plain", "plain", "filter", "handler"]);
}

#[test]
fn flow_respects_priority_ties_and_rejected_filters() {
    let ctx = Context::new();
    let emitter = Arc::new(EventEmitter::default());
    emitter.on(&ctx, record).unwrap();
    emitter
        .on(
            &ctx,
            action(|_: &Trace| Flow::Stop)
                .filter(|e: &Trace| {
                    e.push("rejected");
                    false
                })
                .priority(20),
        )
        .unwrap();
    emitter
        .on(&ctx, action(|e: &Trace| e.push("first")).priority(10))
        .unwrap();
    emitter
        .on(
            &ctx,
            action(|e: &Trace| {
                e.push("stop");
                Flow::Stop
            })
            .priority(10),
        )
        .unwrap();
    emitter
        .on(&ctx, action(|e: &Trace| e.push("last")).priority(10))
        .unwrap();
    let trace = Trace::default();
    emitter.emit(&trace);
    assert_eq!(*trace.0.lock(), ["rejected", "first", "stop"]);
}

#[test]
fn flow_stop_preserves_skipped_once_listener() {
    let ctx = Context::new();
    let emitter = Arc::new(EventEmitter::default());
    emitter
        .on(&ctx, action(|_: &Trace| Flow::Stop).once())
        .unwrap();
    emitter.on(&ctx, action(record).once()).unwrap();
    let trace = Trace::default();
    emitter.emit(&trace);
    assert!(trace.0.lock().is_empty());
    emitter.emit(&trace);
    assert_eq!(*trace.0.lock(), ["plain"]);
    emitter.emit(&trace);
    assert_eq!(*trace.0.lock(), ["plain"]);
}

#[test]
fn flow_nested_stop_leaves_outer_and_next_emissions_running() {
    let ctx = Context::new();
    let emitter = Arc::new(EventEmitter::default());
    let nested = Arc::downgrade(&emitter);
    let subscription = emitter
        .on(
            &ctx,
            action(move |e: &Trace| {
                nested.upgrade().unwrap().emit(e);
                e.push("outer");
            })
            .once(),
        )
        .unwrap();
    emitter
        .on(
            &ctx,
            action(|e: &Trace| {
                e.push("nested");
                Flow::Stop
            })
            .once(),
        )
        .unwrap();
    emitter.on(&ctx, record).unwrap();
    let trace = Trace::default();
    emitter.emit(&trace);
    subscription.dispose().unwrap();
    assert_eq!(*trace.0.lock(), ["nested", "outer", "plain"]);
    emitter.emit(&trace);
    assert_eq!(*trace.0.lock(), ["nested", "outer", "plain", "plain"]);
}

#[test]
fn flow_custom_handle_stops_after_one_call() {
    struct Custom;
    impl Action<Trace> for Custom {
        fn handle(&self, e: &Trace) -> Flow {
            e.push("handle");
            Flow::Stop
        }
    }
    let ctx = Context::new();
    let emitter = Arc::new(EventEmitter::default());
    emitter.on(&ctx, Custom).unwrap();
    emitter.on(&ctx, record).unwrap();
    let trace = Trace::default();
    emitter.emit(&trace);
    assert_eq!(*trace.0.lock(), ["handle"]);
}
