---
"veynu-event-go": minor:breaking
---

Replace `event.New(ctx)` with `emitter := event.New()` and share the pointer across plugins. Pass the owning context to `emitter.On[E](ctx, handler)`. Remove error checks from `New` and `Emit`. Dispose of each plugin’s context on unload.
