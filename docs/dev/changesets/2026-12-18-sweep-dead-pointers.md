# 2026-12-18 — Daemon startup sweep of dead-owner session pointers

**Type:** Bug Fix

`#session-isolation` 2/5 ([#1244](https://github.com/uppin/tddy-coder/pull/1244)).

During `tddy-daemon` startup (`runtime::build`), before the session host serves RPCs or resumes agents, `sweep_what_the_last_run_left` sweeps `<tddy_data_dir>/sessions/*/session.json`, `<tddy_data_dir>/sessions/*/context/session.json`, and `<tddy_data_dir>/headless/*/session.json` and removes pointers whose owner is a dead process on this host. Live local-owner, remote-host-owned, ownerless, and unparseable/unreadable pointers are preserved (with non-fatal warnings logged), and git repositories and worktrees are never scanned or mutated.

- **`tddy-agent-launch`**: added `session_pointer_sweep::{StalePointerSweepReport, sweep_stale_session_pointers, sweep_stale_session_pointers_on}` in `src/session_pointer_sweep.rs` through `tddy_fs::Fs` ([entry](../../../packages/tddy-agent-launch/docs/changesets/2026-12-18-sweep-dead-pointers.md)).
- **`tddy-daemon`**: wired `sweep_stale_session_pointers(tddy_data_dir)` into `src/runtime/last_run_sweep.rs::sweep_what_the_last_run_left`, logging removed count at `info` and warnings at `warn` ([entry](../../../packages/tddy-daemon/docs/changesets/2026-12-18-sweep-dead-pointers.md)).
- Product changelog: [docs/ft/daemon/changelog/2026-12-18-sweep-dead-pointers.md](../../ft/daemon/changelog/2026-12-18-sweep-dead-pointers.md).
