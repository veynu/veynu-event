---
"veynu-event": minor:breaking
---

Return `Flow::Stop` from a handler to skip the remaining filters and handlers in the current `emit` call.

Replace `action::<E, _>` with `action::<E, _, _>` to infer the handler's return type. In Rust 2024, closures that only panic may need an explicit `-> ()` return type.
