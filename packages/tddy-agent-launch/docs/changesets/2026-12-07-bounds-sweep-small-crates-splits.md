# 2026-12-07 — `log_follower.rs` 536 ➜ 403 production lines

**Type:** Refactor

The `#bounds` sweep split `src/log_follower.rs`: the offset-persistence group —
`remove_if_present_on`, the `FollowOffset` struct with its `Default` and inherent impls, and
`write_atomically` — moved by the restructure engine into `log_follower/offset.rs` (144 lines).
`FollowOffset` keeps its old path resolving through a `pub use` facade in `log_follower.rs`
(`remote_hook_follower.rs` re-exports it, and tests and other packages reach it there); the
follower and reader functions (`follow`, `follow_polling`, `read_stream`, …) stay. Behaviour
unchanged: 653 tests green before and after, scoped clippy and rustfmt clean, every moved statement
accounted for. Cross-package entry:
[`docs/dev/changesets/2026-12-07-bounds-sweep-small-crates-splits.md`](../../../../docs/dev/changesets/2026-12-07-bounds-sweep-small-crates-splits.md).
