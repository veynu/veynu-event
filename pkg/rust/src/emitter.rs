use std::{
    any::{Any, TypeId},
    collections::{HashMap, hash_map},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

use ecow::EcoVec;
use parking_lot::RwLock;

use veynu::{Context, Disposable, Result};

use crate::{Action, Event, Flow};

type Callback = dyn Fn(&dyn Any) -> Flow + Send + Sync;

#[derive(Clone)]
struct Listener {
    priority: i32,
    handle: Arc<Callback>,
}

impl Listener {
    fn new<E: Event>(action: impl Action<E>, disposable: Disposable) -> Self {
        let priority = action.priority();
        let handle: Arc<Callback> = if action.once() {
            let fired = AtomicBool::new(false);
            Arc::new(move |event| {
                if fired.load(Ordering::Relaxed) {
                    return Flow::Continue;
                }
                let Some(event) = event.downcast_ref::<E>() else {
                    return Flow::Continue;
                };
                if !action.matches(event) {
                    return Flow::Continue;
                }
                if fired.swap(true, Ordering::Relaxed) {
                    return Flow::Continue;
                }
                let _ = disposable.dispose();
                action.handle(event)
            })
        } else {
            Arc::new(move |event| {
                let Some(event) = event.downcast_ref::<E>() else {
                    return Flow::Continue;
                };
                if !action.matches(event) {
                    return Flow::Continue;
                }
                action.handle(event)
            })
        };
        Self { priority, handle }
    }
}

#[derive(Default)]
pub struct EventEmitter {
    listeners: RwLock<HashMap<TypeId, EcoVec<Listener>>>,
}

impl EventEmitter {
    pub fn on<E: Event, A: Action<E>>(
        self: &Arc<Self>,
        ctx: &Context,
        action: A,
    ) -> Result<Disposable> {
        let mut prepared = None;
        let disposable = ctx.effect_with(|handle| {
            let listener = Listener::new::<E>(action, handle);
            let weak = Arc::downgrade(&listener.handle);
            let emitter = Arc::downgrade(self);
            prepared = Some(listener);
            let cleanup = scopeguard::guard(emitter, move |emitter| {
                if let (Some(emitter), Some(listener)) = (emitter.upgrade(), weak.upgrade()) {
                    emitter.remove(TypeId::of::<E>(), &listener);
                }
            });
            move || drop(cleanup)
        })?;
        if let Some(listener) = prepared {
            self.insert(ctx, TypeId::of::<E>(), listener);
        }
        Ok(disposable)
    }

    pub fn emit<E: Event>(&self, event: &E) {
        let snapshot = self.listeners.read().get(&TypeId::of::<E>()).cloned();
        let Some(entries) = snapshot else { return };
        for listener in entries.iter() {
            if (listener.handle)(event) == Flow::Stop {
                break;
            }
        }
    }
}

impl EventEmitter {
    fn insert(&self, ctx: &Context, type_id: TypeId, listener: Listener) {
        let mut listeners = self.listeners.write();
        if !ctx.is_active() {
            return;
        }
        let entries = listeners
            .entry(type_id)
            .or_insert_with(|| EcoVec::with_capacity(2));
        let index = entries.partition_point(|current| current.priority >= listener.priority);
        entries.insert(index, listener);
    }

    fn remove(&self, type_id: TypeId, listener: &Arc<Callback>) {
        let mut listeners = self.listeners.write();
        let hash_map::Entry::Occupied(mut slot) = listeners.entry(type_id) else {
            return;
        };
        let entries = slot.get_mut();
        let Some(index) = entries
            .iter()
            .rposition(|entry| Arc::ptr_eq(&entry.handle, listener))
        else {
            return;
        };
        if entries.len() == 1 {
            slot.remove();
        } else {
            entries.remove(index);
        }
    }
}
