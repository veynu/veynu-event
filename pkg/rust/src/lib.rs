//! Synchronous, typed events with shared emitters and context-scoped subscriptions.
//!
//! Register a closure with [`EventEmitter::on`] or use [`action()`] to add filters
//! and set its priority. [`EventEmitter::emit`] borrows the event for dispatch.
//!
//! ```
//! use std::sync::Arc;
//! use veynu::Context;
//! use veynu_event::{Event, EventEmitter, SmolStr, action};
//!
//! struct Reading(i32);
//! impl Event for Reading {
//!     fn name() -> SmolStr { "reading".into() }
//! }
//!
//! let emitter = Arc::new(EventEmitter::default());
//! let ctx = Context::new();
//! let subscription = emitter.on(
//!     &ctx,
//!     action(|r: &Reading| println!("Frost warning: {}°C", r.0))
//!         .filter(|r| r.0 <= 0),
//! )?;
//! emitter.emit(&Reading(-2));
//! subscription.dispose()?;
//! emitter.emit(&Reading(-3));
//! # Ok::<(), veynu::Error>(())
//! ```

use std::any::Any;

pub use veynu::SmolStr;

mod action;
pub use action::{Action, ActionBuilder, Flow, action};

mod emitter;
pub use emitter::EventEmitter;

/// A concrete event type. Types with the same name still receive separate dispatches.
pub trait Event: Any + Send + Sync {
    /// Returns the stable name used for registration and emission.
    fn name() -> SmolStr;
}
