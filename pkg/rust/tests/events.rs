use std::{
    panic::{AssertUnwindSafe, catch_unwind},
    sync::{Arc, OnceLock},
};

use parking_lot::Mutex;
use veynu::{Context, Disposable, Error, Service, SmolStr};
use veynu_event::{Action, Event, EventBus, Flow, action};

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
fn same_name_routes_by_concrete_type() {
    struct Other(Trace);
    impl Event for Other {
        fn name() -> SmolStr {
            Trace::name()
        }
    }
    let bus = EventBus::new(&Context::new()).unwrap();
    let trace = Trace::default();
    bus.emit(&trace).unwrap();
    bus.on(record).unwrap();
    let label = "captured";
    bus.on(move |e: &Trace| e.push(label)).unwrap();
    bus.on(|e: &Other| e.0.push("other")).unwrap();
    bus.emit(&trace).unwrap();
    let other = Other(trace);
    bus.emit(&other).unwrap();
    assert_eq!(*other.0.0.lock(), ["plain", "captured", "other"]);
}

#[test]
fn filters_run_in_order_until_rejection() {
    let bus = EventBus::new(&Context::new()).unwrap();
    for (first, second) in [(false, true), (true, false), (true, true)] {
        bus.on(action(record)
            .filter(move |e: &Trace| {
                e.push("first");
                first
            })
            .filter(move |e: &Trace| {
                e.push("second");
                second
            }))
        .unwrap();
    }
    let trace = Trace::default();
    bus.emit(&trace).unwrap();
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
        fn handle(&self, e: &Trace) {
            e.push("custom");
        }
    }
    let bus = EventBus::new(&Context::new()).unwrap();
    bus.on(action(|e: &Trace| e.push("low")).priority(-100))
        .unwrap();
    bus.on(record).unwrap();
    bus.on(Custom(true)).unwrap();
    bus.on(Custom(false)).unwrap();
    bus.on(action(|e: &Trace| e.push("normal")).priority(0))
        .unwrap();
    bus.on(action(|e: &Trace| e.push("high")).priority(100))
        .unwrap();
    let trace = Trace::default();
    bus.emit(&trace).unwrap();
    assert_eq!(
        *trace.0.lock(),
        ["custom", "high", "plain", "normal", "low"]
    );
}

#[test]
fn once_waits_for_a_match_and_disposes_before_recursive_emit() {
    let bus = EventBus::new(&Context::new()).unwrap();
    bus.on(record).unwrap();
    let handle = Arc::new(OnceLock::<Disposable>::new());
    let current = handle.clone();
    let nested = bus.clone();
    let subscription = bus
        .on(action(move |e: &Trace| {
            assert!(current.get().unwrap().is_disposed());
            e.push("once");
            nested.emit(e).unwrap();
        })
        .once()
        .filter(|e: &Trace| !e.0.lock().is_empty())
        .priority(10))
        .unwrap();
    assert!(handle.set(subscription.clone()).is_ok());
    let trace = Trace::default();
    bus.emit(&trace).unwrap();
    assert!(!subscription.is_disposed());
    bus.emit(&trace).unwrap();
    bus.emit(&trace).unwrap();
    assert_eq!(
        *trace.0.lock(),
        ["plain", "once", "plain", "plain", "plain"]
    );
}

#[test]
fn once_nested_match_skips_the_outer_snapshot_filter() {
    let ctx = Context::new();
    let bus = EventBus::new(&ctx).unwrap();
    bus.on(record).unwrap();
    bus.on(action(|e: &Trace| e.push("once"))
        .priority(10)
        .filter(|e: &Trace| {
            e.push("filter");
            true
        })
        .once())
        .unwrap();
    let nested = bus.clone();
    bus.on(action(move |e: &Trace| {
        if e.0.lock().is_empty() {
            e.push("outer");
            nested.emit(e).unwrap();
        }
    })
    .priority(20))
        .unwrap();
    let trace = Trace::default();
    bus.emit(&trace).unwrap();
    assert_eq!(
        *trace.0.lock(),
        ["outer", "filter", "once", "plain", "plain"]
    );
    ctx.dispose().unwrap();
}

#[test]
fn once_registrations_are_independent_and_can_be_disposed_before_matching() {
    let root = Context::new();
    let child = root.child().unwrap();
    let bus = EventBus::new(&root).unwrap();
    let first = bus.on(action(record).once()).unwrap();
    let second = bus.on(action(record).once()).unwrap();
    let manual = bus.on(action(record).once()).unwrap();
    let scoped = EventBus::new(&child)
        .unwrap()
        .on(action(record).once())
        .unwrap();
    manual.dispose().unwrap();
    child.dispose().unwrap();
    assert!(scoped.is_disposed());
    assert!(!first.is_disposed());
    assert!(!second.is_disposed());
    let trace = Trace::default();
    bus.emit(&trace).unwrap();
    assert!(first.is_disposed());
    assert!(second.is_disposed());
    bus.emit(&trace).unwrap();
    assert_eq!(*trace.0.lock(), ["plain", "plain"]);
}

#[test]
fn once_survives_filter_panic_but_is_consumed_by_handler_panic() {
    let bus = EventBus::new(&Context::new()).unwrap();
    let subscription = bus
        .on(action(|_: &Trace| -> () { panic!("handler") })
            .filter(|e: &Trace| {
                if e.0.lock().is_empty() {
                    e.push("filter");
                    panic!("filter");
                }
                true
            })
            .once())
        .unwrap();
    bus.on(record).unwrap();
    let trace = Trace::default();
    for expected in ["filter", "handler"] {
        let error = catch_unwind(AssertUnwindSafe(|| bus.emit(&trace))).unwrap_err();
        assert_eq!(error.downcast_ref::<&str>(), Some(&expected));
        assert_eq!(subscription.is_disposed(), expected == "handler");
    }
    bus.emit(&trace).unwrap();
    assert_eq!(*trace.0.lock(), ["filter", "plain"]);
}

#[test]
fn each_disposable_removes_only_its_registration() {
    let bus = EventBus::new(&Context::new()).unwrap();
    let first = bus.on(record).unwrap();
    let second = bus.on(record).unwrap();
    let trace = Trace::default();
    bus.emit(&trace).unwrap();
    assert_eq!(*trace.0.lock(), ["plain", "plain"]);
    first.clone().dispose().unwrap();
    first.dispose().unwrap();
    bus.emit(&trace).unwrap();
    second.dispose().unwrap();
    bus.emit(&trace).unwrap();
    assert_eq!(*trace.0.lock(), ["plain"; 3]);
}

#[test]
fn nested_emit_sees_changes_while_outer_emit_keeps_snapshot() {
    let ctx = Context::new();
    let bus = EventBus::new(&ctx).unwrap();
    let old = bus.on(record).unwrap();
    let nested = bus.clone();
    bus.on(action(move |e: &Trace| {
        if e.0.lock().is_empty() {
            e.push("outer");
            old.dispose().unwrap();
            nested.on(|e: &Trace| e.push("new")).unwrap();
            nested.emit(e).unwrap();
        } else {
            e.push("nested");
        }
    })
    .priority(100))
        .unwrap();
    let trace = Trace::default();
    bus.emit(&trace).unwrap();
    assert_eq!(*trace.0.lock(), ["outer", "nested", "new", "plain"]);
    ctx.dispose().unwrap();
}

#[test]
fn panic_aborts_dispatch_and_bus_remains_usable() {
    let bus = EventBus::new(&Context::new()).unwrap();
    let bad = bus.on(|_: &Trace| -> () { panic!("listener") }).unwrap();
    bus.on(record).unwrap();
    let trace = Trace::default();
    let error = catch_unwind(AssertUnwindSafe(|| bus.emit(&trace))).unwrap_err();
    assert_eq!(error.downcast_ref::<&str>(), Some(&"listener"));
    assert!(trace.0.lock().is_empty());
    bad.dispose().unwrap();
    bus.emit(&trace).unwrap();
    assert_eq!(*trace.0.lock(), ["plain"]);
}

#[test]
fn child_first_registry_survives_with_only_parent_subscription() {
    let parent = Context::new();
    let child = parent.child().unwrap();
    EventBus::new(&child)
        .unwrap()
        .on(|e: &Trace| e.push("child"))
        .unwrap();
    EventBus::new(&parent).unwrap().on(record).unwrap();
    child.dispose().unwrap();
    let fresh = EventBus::new(&parent).unwrap();
    let trace = Trace::default();
    fresh.emit(&trace).unwrap();
    assert_eq!(*trace.0.lock(), ["plain"]);
    fresh.on(|e: &Trace| e.push("fresh")).unwrap();
    EventBus::new(&parent).unwrap().emit(&trace).unwrap();
    assert_eq!(*trace.0.lock(), ["plain", "plain", "fresh"]);
}

#[test]
fn existing_and_fresh_parent_buses_share_after_first_child_disposes() {
    let parent = Context::new();
    let child = parent.child().unwrap();
    let child_bus = EventBus::new(&child).unwrap();
    let existing = EventBus::new(&parent).unwrap();
    existing.on(record).unwrap();
    child.dispose().unwrap();
    drop(child_bus);
    let fresh = EventBus::new(&parent).unwrap();
    fresh.on(|e: &Trace| e.push("fresh")).unwrap();
    for bus in [fresh, existing] {
        let trace = Trace::default();
        bus.emit(&trace).unwrap();
        assert_eq!(*trace.0.lock(), ["plain", "fresh"]);
    }
}

#[test]
fn siblings_share_listeners_until_their_own_context_is_disposed() {
    let root = Context::new();
    let parent = EventBus::new(&root).unwrap();
    let child = root.child().unwrap();
    let left = EventBus::new(&child).unwrap();
    let right = EventBus::new(&root.child().unwrap()).unwrap();
    left.on(record).unwrap();
    right.on(|e: &Trace| e.push("right")).unwrap();
    let trace = Trace::default();
    right.emit(&trace).unwrap();
    child.dispose().unwrap();
    parent.emit(&trace).unwrap();
    assert_eq!(*trace.0.lock(), ["plain", "right", "right"]);
    assert!(matches!(left.emit(&trace), Err(Error::ContextInactive)));
    root.dispose().unwrap();
    for bus in [parent, right] {
        assert!(matches!(bus.on(record), Err(Error::ContextInactive)));
        assert!(matches!(bus.emit(&trace), Err(Error::ContextInactive)));
    }
    assert!(matches!(EventBus::new(&root), Err(Error::ContextInactive)));
}

#[test]
fn fork_snapshots_existing_registry_join_links_it_and_isolate_starts_empty() {
    let root = Context::new();
    let early = root.fork().unwrap();
    let joined = Context::new();
    joined.join(&root).unwrap();
    let parent = EventBus::new(&root).unwrap();
    parent.on(record).unwrap();
    let fork = EventBus::new(&root.fork().unwrap()).unwrap();
    fork.on(|e: &Trace| e.push("fork")).unwrap();
    let linked = EventBus::new(&joined).unwrap();
    linked.on(|e: &Trace| e.push("joined")).unwrap();
    for bus in [parent, fork, linked] {
        let trace = Trace::default();
        bus.emit(&trace).unwrap();
        assert_eq!(*trace.0.lock(), ["plain", "fork", "joined"]);
    }
    for ctx in [early, root.isolate().unwrap()] {
        let trace = Trace::default();
        EventBus::new(&ctx).unwrap().emit(&trace).unwrap();
        assert!(trace.0.lock().is_empty());
    }
}

struct Conflict;
impl Service for Conflict {
    fn name() -> SmolStr {
        "veynu.event".into()
    }
}

#[test]
fn conflicting_service_prevents_bus_creation() {
    let ctx = Context::new();
    let registration = ctx.provide(Arc::new(Conflict)).unwrap();
    assert!(
        matches!(EventBus::new(&ctx), Err(Error::DuplicateService(name)) if name == Conflict::name())
    );
    registration.dispose().unwrap();
    EventBus::new(&ctx).unwrap();
}

#[test]
fn joined_conflict_rejects_first_bus_without_shadowing_service() {
    let receiver = Context::new();
    let target = Context::new();
    let conflict = Arc::new(Conflict);
    target.provide(conflict.clone()).unwrap();
    receiver.join(&target).unwrap();
    assert!(
        matches!(EventBus::new(&receiver), Err(Error::DuplicateService(name)) if name == Conflict::name())
    );
    assert!(Arc::ptr_eq(
        &receiver.require::<Conflict>().unwrap(),
        &conflict
    ));
}

#[test]
fn late_joined_registry_does_not_merge_existing_buses() {
    let receiver = Context::new();
    let target = Context::new();
    let link = receiver.join(&target).unwrap();
    let local = EventBus::new(&receiver).unwrap();
    local.on(record).unwrap();
    let remote = EventBus::new(&target).unwrap();
    remote.on(|e: &Trace| e.push("remote")).unwrap();
    assert!(
        matches!(EventBus::new(&receiver), Err(Error::DuplicateService(name)) if name == Conflict::name())
    );
    let trace = Trace::default();
    local.emit(&trace).unwrap();
    assert_eq!(*trace.0.lock(), ["plain"]);
    remote.emit(&trace).unwrap();
    assert_eq!(*trace.0.lock(), ["plain", "remote"]);
    link.dispose().unwrap();
    EventBus::new(&receiver).unwrap().emit(&trace).unwrap();
    assert_eq!(*trace.0.lock(), ["plain", "remote", "plain"]);
}

fn check_transient_bus(parent_first: bool) {
    let parent = Context::new();
    let child = parent.child().unwrap();
    drop(EventBus::new(&child).unwrap());
    if parent_first {
        drop(EventBus::new(&parent).unwrap());
    }
    let fork = parent.fork().unwrap();
    if !parent_first {
        drop(EventBus::new(&fork).unwrap());
    }
    child.dispose().unwrap();
    EventBus::new(&parent).unwrap().on(record).unwrap();
    let trace = Trace::default();
    EventBus::new(&fork).unwrap().emit(&trace).unwrap();
    assert_eq!(*trace.0.lock(), ["plain"]);
}

#[test]
fn transient_parent_bus_keeps_child_registry_for_fork() {
    check_transient_bus(true);
}

#[test]
fn transient_fork_bus_keeps_child_registry_for_parent() {
    check_transient_bus(false);
}

#[test]
fn flow_stops_before_later_filters_and_handlers() {
    assert_eq!(Flow::default(), Flow::Continue);
    let bus = EventBus::new(&Context::new()).unwrap();
    bus.on(record).unwrap();
    bus.on(|e: &Trace| {
        if e.0.lock().len() == 1 {
            Flow::Stop
        } else {
            Flow::Continue
        }
    })
    .unwrap();
    bus.on(action(|e: &Trace| e.push("handler")).filter(|e: &Trace| {
        e.push("filter");
        true
    }))
    .unwrap();
    let trace = Trace::default();
    bus.emit(&trace).unwrap();
    assert_eq!(*trace.0.lock(), ["plain"]);
    bus.emit(&trace).unwrap();
    assert_eq!(*trace.0.lock(), ["plain", "plain", "filter", "handler"]);
}

#[test]
fn flow_respects_priority_ties_and_rejected_filters() {
    let bus = EventBus::new(&Context::new()).unwrap();
    bus.on(record).unwrap();
    bus.on(action(|_: &Trace| Flow::Stop)
        .filter(|e: &Trace| {
            e.push("rejected");
            false
        })
        .priority(20))
        .unwrap();
    bus.on(action(|e: &Trace| e.push("first")).priority(10))
        .unwrap();
    bus.on(action(|e: &Trace| {
        e.push("stop");
        Flow::Stop
    })
    .priority(10))
        .unwrap();
    bus.on(action(|e: &Trace| e.push("last")).priority(10))
        .unwrap();
    let trace = Trace::default();
    bus.emit(&trace).unwrap();
    assert_eq!(*trace.0.lock(), ["rejected", "first", "stop"]);
}

#[test]
fn flow_stop_preserves_skipped_once_listener() {
    let bus = EventBus::new(&Context::new()).unwrap();
    let stop = bus.on(action(|_: &Trace| Flow::Stop).once()).unwrap();
    let skipped = bus.on(action(record).once()).unwrap();
    let trace = Trace::default();
    bus.emit(&trace).unwrap();
    assert!(stop.is_disposed());
    assert!(!skipped.is_disposed());
    assert!(trace.0.lock().is_empty());
    bus.emit(&trace).unwrap();
    assert!(skipped.is_disposed());
    assert_eq!(*trace.0.lock(), ["plain"]);
}

#[test]
fn flow_nested_stop_leaves_outer_and_next_emissions_running() {
    let bus = EventBus::new(&Context::new()).unwrap();
    let nested = bus.clone();
    let subscription = bus
        .on(action(move |e: &Trace| {
            nested.emit(e).unwrap();
            e.push("outer");
        })
        .once())
        .unwrap();
    bus.on(action(|e: &Trace| {
        e.push("nested");
        Flow::Stop
    })
    .once())
        .unwrap();
    bus.on(record).unwrap();
    let trace = Trace::default();
    bus.emit(&trace).unwrap();
    subscription.dispose().unwrap();
    assert_eq!(*trace.0.lock(), ["nested", "outer", "plain"]);
    bus.emit(&trace).unwrap();
    assert_eq!(*trace.0.lock(), ["nested", "outer", "plain", "plain"]);
}

#[test]
fn flow_custom_dispatch_can_stop() {
    struct Custom;
    impl Action<Trace> for Custom {
        fn handle(&self, e: &Trace) {
            e.push("handle");
        }
        fn dispatch(&self, e: &Trace) -> Flow {
            e.push("dispatch");
            Flow::Stop
        }
    }
    let bus = EventBus::new(&Context::new()).unwrap();
    bus.on(Custom).unwrap();
    bus.on(record).unwrap();
    let trace = Trace::default();
    bus.emit(&trace).unwrap();
    assert_eq!(*trace.0.lock(), ["dispatch"]);
}
