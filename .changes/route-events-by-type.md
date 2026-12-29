---
"veynu-event": minor:breaking
---

Route events by concrete Rust type. Remove manual `impl Event` blocks and calls to `Event::name()`. Every `Send + Sync + 'static` type now implements `Event` automatically. Type aliases share a route. Use a newtype to give a payload its own route.
