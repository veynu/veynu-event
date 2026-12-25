---
"veynu-event": minor:breaking
---

Rename `Action::is_once` to `Action::once`. When upgrading from 0.3 to 0.4, rename custom overrides and calls. Use `Action::once(&builder)` to read the flag. The existing `builder.once()` still enables one-shot handling.
