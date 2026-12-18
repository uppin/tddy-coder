# Daemon Startup Sweep of Dead-Owner Session Pointers - PRD

**Date**: 2026-12-15
**PRD Type**: Bug Fix

## Affected Features

- **Primary Feature**: [Claude CLI Session](../claude-cli-session.md) - Stale session pointers left in `<tddy_data_dir>` by a hard-stopped daemon are cleared before any agent is resumed or re-attached
- **Related Feature 1**: [Session Agent Roster](../session-agent-roster.md) - Headless conversation session pointers under `<tddy_data_dir>/headless/` are covered by the same dead-owner sweep

## Summary

At daemon startup — inside `sweep_what_the_last_run_left`, strictly before the `DaemonSessionHost` serves RPCs, re-attaches live tmux tabs, or resumes any agent — the daemon scans `<tddy_data_dir>/sessions/*/session.json` and `<tddy_data_dir>/headless/*/session.json` and removes every pointer whose `owner` is on this host and whose pid is no longer running.

## Background

Session pointers are normally removed by the agent's exit hook or `DeleteSession`, both of which require a live daemon. When a daemon or Tddy Desktop is hard-stopped (`kill -9`, crash, force-quit), every local `session.json` it wrote remains on disk with a dead owner pid. On restart, a stale pointer for a session that has not yet resumed (or never resumes) causes resume-order races and lingering stale state. Because per-session pointers belong strictly under `<tddy_data_dir>` (never inside git repositories), the daemon can sweep its own data directory deterministically without touching any repository checkout.

## Proposed Changes

### What's Changing
- Add `tddy_agent_launch::session_pointer_sweep::{sweep_stale_session_pointers, sweep_stale_session_pointers_on, StalePointerSweepReport}` scanning `<tddy_data_dir>/sessions/*/session.json` and `<tddy_data_dir>/headless/*/session.json` through `tddy_fs::Fs`.
- Remove a pointer **only** when it parses as `SessionPointer`, has `owner = Some(owner)`, `owner.is_on_this_host()`, and `!owner.is_running()`.
- Preserve pointers owned by a live process on this host, pointers owned on another host, ownerless pointers, and unparseable files (logging a warning on unparseable files or per-entry I/O failures without aborting the sweep).
- Wire `sweep_stale_session_pointers` into `packages/tddy-daemon/src/runtime/last_run_sweep.rs` inside `sweep_what_the_last_run_left`, which runs during `runtime::build` before the host serves or resumes agents.

### What's Staying the Same
- No git repository or worktree is ever scanned or mutated by the startup sweep.
- Existing `sweep_headless_files` and `drop_old_project_stack_records` startup sweeps remain in `last_run_sweep.rs`.
- `mount_host.rs` is not modified (it already invokes `sweep_what_the_last_run_left`).

## Impact Analysis

### Technical Impact
- `tddy-agent-launch`: new module `src/session_pointer_sweep.rs` + integration/unit tests `tests/session_pointer_sweep.rs`.
- `tddy-daemon`: wiring call in `src/runtime/last_run_sweep.rs` + acceptance test `tests/startup_session_pointer_sweep.rs` (registered in `tests/test_placement.rs`).

### User Impact
- After a daemon crash or hard stop, restarting the daemon clears all dead-owner session pointers under `<tddy_data_dir>` before any agent is resumed, eliminating startup resume races.

## Implementation Plan

1. Add `session_pointer_sweep` module to `tddy-agent-launch` with `tddy_fs::Fs`-based scanning and owner-liveness checks.
2. Wire the call into `tddy-daemon/src/runtime/last_run_sweep.rs`.
3. Verify with unit tests in `tddy-agent-launch` and `runtime::build` acceptance test in `tddy-daemon`.

## Acceptance Criteria

- [ ] `runtime::build` removes dead-owner `session.json` files under `<tddy_data_dir>/sessions/<id>/` and `<tddy_data_dir>/headless/<conv>/` before returning the runtime
- [ ] `runtime::build` preserves live-owned, remote-host-owned, ownerless, and unparseable `session.json` files
- [ ] One unreadable or corrupt `session.json` does not stop the sweep from removing dead-owner pointers in other session directories
- [ ] `tddy-daemon` architectural guard tests (`unbundle_endpoint`, `test_placement`, `fs_port`) remain green

## References

### Affected Features (Complete List)
- [Claude CLI Session](../claude-cli-session.md)
- [Session Agent Roster](../session-agent-roster.md)

### Related Documentation
- [tddy-daemon AGENTS.md](../../../../packages/tddy-daemon/AGENTS.md)
- [2026-11-07 session pointer ownership](../../../dev/changesets/2026-11-07-session-pointer-ownership.md)
