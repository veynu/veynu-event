use crate::Event;

/// Controls whether dispatch continues for the current emission.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Flow {
    /// Continue to the next listener.
    #[default]
    Continue,
    /// Skip all remaining filters and handlers in this emission.
    Stop,
}

impl From<()> for Flow {
    fn from(_: ()) -> Self {
        Self::Continue
    }
}

/// A thread-safe listener for events of type `E`.
///
/// Closures implementing `Fn(&E) -> R + Send + Sync + 'static` with `R: Into<Flow>`
/// use the default matching and priority. Returning `()` continues dispatch.
pub trait Action<E: Event>: Send + Sync + 'static {
    /// Returns whether to handle this event. Defaults to `true`.
    fn matches(&self, _: &E) -> bool {
        true
    }

    /// Handles an event accepted by [`Self::matches`].
    fn handle(&self, event: &E);

    /// Handles a matching event and controls dispatch. By default, calls
    /// [`Self::handle`] and returns [`Flow::Continue`].
    fn dispatch(&self, event: &E) -> Flow {
        self.handle(event);
        Flow::Continue
    }

    /// Returns the priority read at registration. Defaults to zero.
    /// Higher priorities run first, with ties in registration order.
    fn priority(&self) -> i32 {
        0
    }

    /// Returns whether each registration handles at most one matching event. Defaults to `false`.
    fn once(&self) -> bool {
        false
    }
}

impl<E, H, R> Action<E> for H
where
    E: Event,
    H: Fn(&E) -> R + Send + Sync + 'static,
    R: Into<Flow>,
{
    fn handle(&self, event: &E) {
        self(event);
    }

    fn dispatch(&self, event: &E) -> Flow {
        self(event).into()
    }
}

/// An [`Action`] configured with [`action()`] and ready to pass to [`crate::EventBus::on`].
pub struct ActionBuilder<H, F> {
    handler: H,
    filter: F,
    priority: i32,
    once: bool,
}

/// Wraps a handler in an action that accepts every event of type `E` at priority zero.
pub fn action<E: Event, H: Fn(&E) -> R, R: Into<Flow>>(
    handler: H,
) -> ActionBuilder<H, impl Fn(&E) -> bool> {
    ActionBuilder {
        handler,
        filter: |_: &E| true,
        priority: 0,
        once: false,
    }
}

impl<H, F> ActionBuilder<H, F> {
    /// Adds a required predicate. Predicates run in the order added and stop
    /// at the first rejection, skipping the handler.
    pub fn filter<E: Event>(
        self,
        predicate: impl Fn(&E) -> bool,
    ) -> ActionBuilder<H, impl Fn(&E) -> bool>
    where
        F: Fn(&E) -> bool,
    {
        ActionBuilder {
            handler: self.handler,
            filter: move |event: &E| (self.filter)(event) && predicate(event),
            priority: self.priority,
            once: self.once,
        }
    }

    /// Sets [`Action::once`] to `true`, cancelling each registration before its first matching handler call.
    /// A rejected or panicking filter leaves the registration available.
    pub fn once(mut self) -> Self {
        self.once = true;
        self
    }

    /// Sets the [`Action::priority`], replacing any previous value.
    pub fn priority(mut self, priority: i32) -> Self {
        self.priority = priority;
        self
    }
}

impl<E, H, F, R> Action<E> for ActionBuilder<H, F>
where
    E: Event,
    H: Fn(&E) -> R + Send + Sync + 'static,
    R: Into<Flow>,
    F: Fn(&E) -> bool + Send + Sync + 'static,
{
    fn matches(&self, event: &E) -> bool {
        (self.filter)(event)
    }

    fn handle(&self, event: &E) {
        (self.handler)(event);
    }

    fn dispatch(&self, event: &E) -> Flow {
        (self.handler)(event).into()
    }

    fn priority(&self) -> i32 {
        self.priority
    }

    fn once(&self) -> bool {
        self.once
    }
}
