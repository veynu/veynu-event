# Changes

If your PR requires a version bump, add a descriptively named `.md` file in this folder. List only the affected packages and write one user-facing summary for the changelog.

For example, a fix that affects both Rust and Go could look like this.

```md
---
"veynu-event": patch:bug
"veynu-event-go": patch:bug
---

Fixed a bug that caused listeners to receive the same event twice.
```

Choose a bump for each package. Use `major` for breaking API changes, `minor` for backward-compatible features, and `patch` for backward-compatible fixes.

Optionally append `:tag` to select a changelog category. For example, `patch:bug` appears under Bug Fixes. Covector defaults to `changes` when you omit the tag. See [config.json](./config.json) for package keys and tags.
