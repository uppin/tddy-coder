# 2026-12-07 — `lib.rs` 510 ➜ 372 production lines

**Type:** Refactor

The `#bounds` sweep split `src-tauri/src/lib.rs` by the operator's decision: the daemon-hosting
group — `start_daemon`, `exit_on_sigterm` and `stop_daemon` — moved by the restructure engine into
`daemon_host.rs` (150 lines), a crate-root child module. `start_daemon` and `stop_daemon` widened
to `pub(crate)` for the callers that stayed. The two `this_process_os_user` variants under
`#[cfg(unix)]`/`#[cfg(not(unix))]` stay in `lib.rs`: the engine cannot anchor cfg-paired items that
share a name (the item path is ambiguous, `#N` disambiguation exists only for impl blocks, and
`anchors --at` resolves by name before it reads a range) — recorded in
`docs/dev/todo/2026-12-07-restructure-cannot-anchor-same-named-cfg-paired-items.md`. The file
lands under the 500-production-line budget with the pair left in place. Behaviour unchanged:
`cargo check --all-targets` clean and the `--lib` suite 55/0 before and after, scoped clippy and
rustfmt clean, every moved statement accounted for. Cross-package entry:
[`docs/dev/changesets/2026-12-07-bounds-sweep-small-crates-splits.md`](../../../../docs/dev/changesets/2026-12-07-bounds-sweep-small-crates-splits.md).
