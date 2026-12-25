use crate::Event;

/// A thread-safe listener for events of type `E`.
///
/// Closures implementing `Fn(&E) + Send + Sync + 'static` implement this
/// trait with the default matching and priority.
pub trait Action<E: Event>: Send + Sync + 'static {
    /// Returns whether to handle this event. Defaults to `true`.
    fn matches(&self, _: &E) -> bool {
        true
    }

    /// Handles an event accepted by [`Self::matches`].
    fn handle(&self, event: &E);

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

impl<E: Event, H: Fn(&E) + Send + Sync + 'static> Action<E> for H {
    fn handle(&self, event: &E) {
        self(event);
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
pub fn action<E: Event, H: Fn(&E)>(handler: H) -> ActionBuilder<H, impl Fn(&E) -> bool> {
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
        H: Fn(&E),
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

impl<E, H, F> Action<E> for ActionBuilder<H, F>
where
    E: Event,
    H: Fn(&E) + Send + Sync + 'static,
    F: Fn(&E) -> bool + Send + Sync + 'static,
{
    fn matches(&self, event: &E) -> bool {
        (self.filter)(event)
    }

    fn handle(&self, event: &E) {
        (self.handler)(event);
    }

    fn priority(&self) -> i32 {
        self.priority
    }

    fn once(&self) -> bool {
        self.once
    }
}
