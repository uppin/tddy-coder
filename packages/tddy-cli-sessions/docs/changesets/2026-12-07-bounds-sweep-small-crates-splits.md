# 2026-12-07 — `tmux_reattach.rs` 534 ➜ 442 production lines

**Type:** Refactor

The `#bounds` sweep split `src/cli_session_manager/tmux_reattach.rs`: the main-exit classification
group — `impl TmuxRun`, `classify_ended_main`, `MainExit` and `classify_main_exit` — moved by the
restructure engine into `tmux_reattach/main_exit.rs` (103 lines). `classify_main_exit`, `MainExit`
and `classify_ended_main` keep their old paths resolving through a facade, which the
`tddy-agent-launch` caller (`cli_harness_tmux.rs`) reaches across the crate boundary; the in-crate
callers were re-pointed. The detach watcher (`DetachWatch`, its registry and back-off) stays.
Behaviour unchanged: 123 tests green before and after, scoped clippy and rustfmt clean, every moved
statement accounted for. Cross-package entry:
[`docs/dev/changesets/2026-12-07-bounds-sweep-small-crates-splits.md`](../../../../docs/dev/changesets/2026-12-07-bounds-sweep-small-crates-splits.md).
