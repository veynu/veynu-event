---
"veynu-event": minor:breaking
---

Replace `EventBus` with a shared `Arc<EventEmitter>`. Create it with `Arc::new(EventEmitter::default())`, keep the emitter alive, and register listeners with `emitter.on(&ctx, handler)?`. The context owns cleanup. Call `emitter.emit(&event)` without `?`.

Move custom `Action::dispatch` logic into `Action::handle` and return `Flow::Continue` or `Flow::Stop`. Closures can still return `()`.
