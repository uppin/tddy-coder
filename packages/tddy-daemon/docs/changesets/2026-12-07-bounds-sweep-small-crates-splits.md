# 2026-12-07 — `runtime/mount.rs` 514 ➜ 387 production lines

**Type:** Refactor

The `#bounds` sweep split `src/runtime/mount.rs`: the five private free functions at its tail —
`bsp_session_resolver`, `chat_workspace_roots`, `operator_workspace_roots`, `start_watch_waker` and
`start_automation_runner` — moved by the restructure engine into
`runtime/mount/workspace_roots.rs` (138 lines). `mount.rs` imports the four its own code calls back
into scope, so in-file callers are unchanged; the four items widened to `pub(super)` for the new
module boundary. `impl BuildContext` (the mount stages, including `mount_session_services` as
reworked by the optional-`github:` change) and the `Mount`/`Shared`/`Served`/`Hosted` types stay.
Behaviour unchanged: the crate compiles with `--tests` before and after (its test suites run on CI
only, per the build-slot rules), scoped clippy and rustfmt clean, every moved statement accounted
for. Cross-package entry:
[`docs/dev/changesets/2026-12-07-bounds-sweep-small-crates-splits.md`](../../../../docs/dev/changesets/2026-12-07-bounds-sweep-small-crates-splits.md).
