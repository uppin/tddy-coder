# 2026-12-06 — `DaemonProjectHome` moves to `project_home/daemon_home.rs`

**Type:** Refactor
**Streak:** `#bounds` n15 of 15 · PR #1174 · base `master` (standalone)

Engine moves (two plans): the per-caller home port — `DaemonProjectHome` with its impl, and
`registered_project` — left `exec_tool/project_home.rs` for `exec_tool/project_home/daemon_home.rs`;
the engine re-pointed the callers in the `project_home` children and `work_item_git_tools` and
widened the moved private members to `pub(super)` for them. `project_home.rs` 534 → 327 whole lines
(**~325 production** — the final measurement that closed
`code-issues/oversized-file-project-home.md`); `daemon_home.rs` 217.

Scoped gates: `cargo check --tests`, clippy `-D warnings`, `cargo fmt` — clean. The package's test
run is CI's: the local baseline build exceeded the build host's disk; master is green on this
package, so the post-move failing set must be empty on CI.
