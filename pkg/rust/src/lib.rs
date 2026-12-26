//! Synchronous, typed events with subscriptions owned by a Veynu [`Context`].
//!
//! Register a closure with [`EventBus::on`] or use [`action()`] to add filters
//! and set its priority. [`EventBus::emit`] borrows the event for dispatch.
//!
//! ```
//! use veynu::{Context, SmolStr};
//! use veynu_event::{Event, EventBus, action};
//!
//! struct Reading(i32);
//! impl Event for Reading {
//!     fn name() -> SmolStr { "reading".into() }
//! }
//!
//! let ctx = Context::new();
//! let bus = EventBus::new(&ctx)?;
//! let subscription = bus.on(
//!     action(|r: &Reading| println!("Frost warning: {}°C", r.0))
//!         .filter(|r| r.0 <= 0),
//! )?;
//! bus.emit(&Reading(-2))?;
//! subscription.dispose()?;
//! ctx.dispose()?;
//! # Ok::<(), veynu::Error>(())
//! ```

use std::{any::Any, sync::Arc};

use veynu::{Context, Disposable, Error, Result, SmolStr};

mod action;
mod shared;

use shared::Shared;

pub use action::{Action, ActionBuilder, Flow, action};

/// A concrete event type. Types with the same name still receive separate dispatches.
pub trait Event: Any + Send + Sync {
    /// Returns the stable name used for registration and emission.
    fn name() -> SmolStr;
}

/// A handle to a listener registry in a [`Context`] scope.
///
/// Children share the parent’s scope. Isolated contexts start empty.
/// `fork` and `extend` take a weak snapshot of an existing local registry,
/// excluding linked registries and later creations. Create the parent bus
/// before forking. Buses, active subscriptions, and each context that calls
/// [`EventBus::new`] successfully keep the registry alive, even on reuse.
/// If all owners disappear before the other side obtains a bus, the
/// snapshot can expire.
///
/// `join` affects lookup only during [`EventBus::new`]. Create the target bus first,
/// then link a receiver without a local registry and create its bus.
/// Unlinking leaves existing buses bound to their registries. If the
/// receiver creates a local registry while the target is empty, the target
/// later creates an independent one. Further `EventBus::new` calls on the
/// receiver fail until unlinking. To share, link a fresh isolated receiver.
///
/// Each bus uses its context for registration and activity checks.
/// Clones share that context.
#[derive(Clone)]
pub struct EventBus {
    ctx: Context,
    shared: Arc<Shared>,
}

impl EventBus {
    /// Reuses the registry visible to `ctx` or installs one in its scope.
    ///
    /// Returns [`Error::ContextInactive`] for an inactive context or
    /// [`Error::DuplicateService`] for a conflicting `veynu.event` service.
    pub fn new(ctx: &Context) -> Result<Self> {
        let shared = Shared::resolve(ctx)?;
        Ok(Self {
            ctx: ctx.clone(),
            shared,
        })
    }

    /// Registers an action until [`Disposable::dispose`] or [`Context::dispose`]
    /// removes it. Dropping the returned handle leaves the registration active.
    /// Each call creates an independent registration. A [`once`](ActionBuilder::once)
    /// action cancels its registration before calling the handler, even if it panics.
    ///
    /// If context disposal starts during setup, the returned handle may
    /// already be disposed. See [`Context::effect_with`].
    ///
    /// Returns [`Error::ContextInactive`] if the context rejects registration.
    pub fn on<E: Event>(&self, action: impl Action<E>) -> Result<Disposable> {
        let shared = self.shared.clone();
        self.ctx.effect_with(move |disposable| {
            let guard = scopeguard::guard(
                shared.insert(action, disposable),
                move |(kind, listener)| shared.remove(&kind, &listener),
            );
            move || drop(guard)
        })
    }

    /// Calls matching actions synchronously in [`Action::priority`] order.
    ///
    /// Each emission takes a snapshot, then releases the registry lock before
    /// running callbacks. Registration and cancellation affect later snapshots,
    /// including nested emissions. Concurrent emissions may call the same action
    /// simultaneously. For [`once`](ActionBuilder::once) actions, concurrent filters
    /// may overlap, but only one matching emission can claim each registration.
    /// Even older snapshots skip a claimed registration.
    /// Returning [`Flow::Stop`] skips remaining filters and handlers in this
    /// emission and leaves the result as `Ok(())`.
    /// A filter or handler panic propagates and stops this emission.
    ///
    /// Returns [`Error::ContextInactive`] if the context is inactive at entry.
    pub fn emit<E: Event>(&self, event: &E) -> Result<()> {
        if !self.ctx.is_active() {
            return Err(Error::ContextInactive);
        }
        for listener in self.shared.get::<E>() {
            if listener(event) == Flow::Stop {
                break;
            }
        }
        Ok(())
    }
}
