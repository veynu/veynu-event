use std::{
    any::Any,
    collections::HashMap,
    sync::{
        Arc, Weak,
        atomic::{AtomicBool, Ordering},
    },
};

use parking_lot::Mutex;
use veynu::{Context, Disposable, Error, Result, Service, SmolStr, WeakContext};

use crate::{Action, Event, Flow};

type DynEvent = dyn Any + Send + Sync;
type Listener = dyn Fn(&DynEvent) -> Flow + Send + Sync;

struct Entry {
    priority: i32,
    listener: Weak<Listener>,
}

#[derive(Default)]
pub(super) struct Shared {
    owner: Context,
    anchors: Mutex<Vec<WeakContext>>,
    listeners: Mutex<HashMap<SmolStr, Vec<Entry>>>,
}

impl Shared {
    pub(super) fn resolve(ctx: &Context) -> Result<Arc<Self>> {
        let mut conflicts = 0;
        loop {
            if !ctx.is_active() {
                return Err(Error::ContextInactive);
            }
            if let Some(service) = ctx.get::<SharedRef>()? {
                if let Some(shared) = service.0.upgrade() {
                    return shared.anchor(ctx);
                }
                conflicts = 0;
                continue;
            }
            if conflicts == 2 {
                return Err(Error::DuplicateService(SharedRef::name()));
            }
            let shared = Arc::new(Self::default());
            shared
                .owner
                .provide(Arc::new(SharedRef(Arc::downgrade(&shared))))?;
            match ctx.extend(&shared.owner) {
                Ok(_) => match ctx.get::<SharedRef>() {
                    Ok(Some(service)) if service.0.ptr_eq(&Arc::downgrade(&shared)) => {
                        return shared.anchor(ctx);
                    }
                    result => {
                        shared.owner.dispose()?;
                        result?;
                        return Err(Error::DuplicateService(SharedRef::name()));
                    }
                },
                Err(Error::DuplicateService(_)) => conflicts += 1,
                Err(err) => return Err(err),
            }
        }
    }

    fn anchor(self: Arc<Self>, ctx: &Context) -> Result<Arc<Self>> {
        let mut retained = Vec::new();
        {
            let mut anchors = self.anchors.lock();
            anchors.retain(|weak| {
                if let Some(context) = weak.upgrade() {
                    let active = context.is_active();
                    retained.push(context);
                    active
                } else {
                    false
                }
            });
            if !ctx.is_active() {
                return Err(Error::ContextInactive);
            }
            if !retained.contains(ctx) {
                let anchor = self.clone();
                ctx.effect(move || drop(anchor))?;
                anchors.push(ctx.downgrade());
            }
        }
        Ok(self)
    }

    pub(super) fn insert<E: Event>(
        &self,
        action: impl Action<E>,
        disposable: Disposable,
    ) -> (SmolStr, Arc<Listener>) {
        let priority = action.priority();
        let listener: Arc<Listener> = if action.once() {
            let claimed = AtomicBool::new(false);
            Arc::new(move |event| {
                if let Some(event) = event.downcast_ref::<E>()
                    && !claimed.load(Ordering::Relaxed)
                    && action.matches(event)
                    && !claimed.swap(true, Ordering::Relaxed)
                {
                    let _ = disposable.dispose();
                    action.dispatch(event)
                } else {
                    Flow::Continue
                }
            })
        } else {
            Arc::new(move |event| {
                if let Some(event) = event.downcast_ref::<E>()
                    && action.matches(event)
                {
                    action.dispatch(event)
                } else {
                    Flow::Continue
                }
            })
        };
        let kind = E::name();
        let mut listeners = self.listeners.lock();
        let entries = listeners.entry(kind.clone()).or_default();
        let index = entries.partition_point(|entry| entry.priority >= priority);
        entries.insert(
            index,
            Entry {
                priority,
                listener: Arc::downgrade(&listener),
            },
        );
        (kind, listener)
    }

    pub(super) fn remove(&self, kind: &SmolStr, listener: &Arc<Listener>) {
        let mut listeners = self.listeners.lock();
        if let Some(entries) = listeners.get_mut(kind) {
            let target = Arc::downgrade(listener);
            entries.retain(|entry| !entry.listener.ptr_eq(&target));
            if entries.is_empty() {
                listeners.remove(kind);
            }
        }
    }

    pub(super) fn get<E: Event>(&self) -> Vec<Arc<Listener>> {
        let kind = E::name();
        let listeners = self.listeners.lock();
        let Some(entries) = listeners.get(&kind) else {
            return Vec::new();
        };
        entries
            .iter()
            .filter_map(|entry| entry.listener.upgrade())
            .collect()
    }
}

struct SharedRef(Weak<Shared>);

impl Service for SharedRef {
    fn name() -> SmolStr {
        SmolStr::new_static("veynu.event")
    }
}
