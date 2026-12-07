# 2026-12-07 — `coder.rs` 549 ➜ 385 production lines

**Type:** Refactor

The `#bounds` sweep split `src/coder.rs`: the `impl RemoteShell for CoderShell` block (156 lines)
moved by the restructure engine into `coder/remote_shell.rs` (171 lines with its imports). A trait
impl is reached through its type, so no caller changed and no facade was needed. The credentials,
workspace-ref and stdin types and the inherent `impl CoderShell` stay in `coder.rs`. Behaviour
unchanged: 90 tests green before and after, scoped clippy and rustfmt clean, every moved statement
accounted for. Cross-package entry:
[`docs/dev/changesets/2026-12-07-bounds-sweep-small-crates-splits.md`](../../../../docs/dev/changesets/2026-12-07-bounds-sweep-small-crates-splits.md).
