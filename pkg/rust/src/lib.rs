//! Synchronous, typed events with shared emitters and context-scoped subscriptions.
//!
//! Register a closure with [`EventEmitter::on`] or use [`action()`] to add filters
//! and set its priority. [`EventEmitter::emit`] borrows the event for dispatch.
//!
//! ```
//! use std::sync::Arc;
//! use veynu::Context;
//! use veynu_event::{EventEmitter, action};
//!
//! struct Reading(i32);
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

/// Implemented automatically for every `Send + Sync + 'static` type. Dispatch uses the concrete type.
pub trait Event: Any + Send + Sync {}

impl<T: Any + Send + Sync> Event for T {}
