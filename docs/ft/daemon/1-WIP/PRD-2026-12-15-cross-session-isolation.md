# Cross-Session and Cross-Project Failure Isolation - PRD

**Date**: 2026-12-15
**PRD Type**: Enhancement

## Affected Features

- **Primary Feature**: [Claude CLI Session](../claude-cli-session.md) - End-to-end guarantee that failures or stale state in one session or project never affect another session
- **Related Feature 1**: [Project Concept](../project-concept.md) - Failures in one project's state (stale pointers, unreadable metadata, unreadable stack/headless directories) do not degrade another project's startup sweep or sessions

## Summary

Harden the daemon's remaining startup sweeps (`sweep_headless_dirs_on` in `tddy-coding-subagent` and `drop_old_project_stack_records_on` in `tddy-changeset`) so a single unreadable/corrupt conversation or project entry never aborts cleanup for other sessions or projects, and prove end-to-end cross-session and cross-project isolation across `tddy-daemon` and the compiled `tddy-tools` binary.

## Background

Nodes `n1` (`n107`), `n2` (`n109`), and `n4` (`n108`) each close one layer of the session-isolation boundary: environment/`--session-file` precedence, pre-resume dead-owner pointer sweeping under `<tddy_data_dir>`, and removing `<repo>/.tddy/session.json` + upward directory walking. Two gaps remain at the whole-system boundary:
1. `sweep_headless_dirs_on` (`packages/tddy-coding-subagent/src/launcher.rs`) and `drop_old_project_stack_records_on` (`packages/tddy-changeset/src/session_work_queue.rs`) currently short-circuit on the first per-entry I/O error (`?`), so one broken conversation or project directory aborts startup cleanup for every sibling session and project.
2. No end-to-end test reproduces the Desktop relaunch incident across multiple projects and sessions together (daemon restart via `runtime::build` + real `tddy-tools --mcp` and per-session `bin/tddy-tools` wrapper + live/stale sibling and parent-repo pointers).

## Proposed Changes

### What's Changing
- **Per-entry failure isolation in startup sweeps**:
  - `tddy_coding_subagent::launcher::sweep_headless_dirs_on`: isolate per-conversation-directory read/remove errors (log warning and continue sweeping remaining conversations) instead of aborting the loop on the first error.
  - `tddy_changeset::session_work_queue::drop_old_project_stack_records_on`: isolate per-project-directory remove errors (log warning and continue dropping remaining projects' old `stacks/` dirs) instead of aborting the loop on the first error.
- **End-to-end cross-session & cross-project isolation acceptance suite (`packages/tddy-daemon/tests/session_isolation.rs`)**:
  - Exercises `tddy_daemon::runtime::build` + the compiled `tddy-tools` binary (via `tddy-workspace-bins::workspace_bin("tddy-tools")`, preserving `unbundle_tools_dependency_dropped.rs`).
  - Verifies the full Desktop relaunch multi-project scenario, live parent-checkout permission/identity non-leakage, ignored legacy `<repo>/.tddy/session.json`, and broken-session/broken-project non-interference during daemon startup.

### What's Staying the Same
- Top-level directory read errors (e.g. unreadable `<tddy_data_dir>/headless` or `<tddy_data_dir>/projects` root when not `NotFound`) still return `Err` to the caller.
- `packages/tddy-daemon/Cargo.toml` still never depends on `tddy-tools`.

## Impact Analysis

### Technical Impact
- `tddy-coding-subagent`: update `sweep_headless_dirs_on` error handling + unit test.
- `tddy-changeset`: update `drop_old_project_stack_records_on` error handling + unit test.
- `tddy-daemon`: add internal dev-dependency `tddy-workspace-bins`, add `tests/session_isolation.rs`, register it in `tests/test_placement.rs`.

### User Impact
- A corrupt or inaccessible directory in one project or session never stops daemon startup cleanup or breaks MCP/CLI tools in any other session or project.

## Implementation Plan

1. Add per-entry error isolation in `sweep_headless_dirs_on` (`tddy-coding-subagent`) and `drop_old_project_stack_records_on` (`tddy-changeset`).
2. Add `tddy-workspace-bins` dev-dep to `tddy-daemon` and implement `packages/tddy-daemon/tests/session_isolation.rs` (registered in `tests/test_placement.rs`).
3. Verify all three crates plus `unbundle_tools_dependency_dropped`, `unbundle_endpoint`, and `test_placement`.

## Acceptance Criteria

- [ ] A corrupt/unremovable entry in one project or headless conversation does not prevent `runtime::build`'s startup sweeps from cleaning sibling projects and sessions
- [ ] After a simulated daemon hard stop across two projects (one with a project-home linked worktree under a parent repo carrying a legacy dead `.tddy/session.json`, and a second project whose dead session never resumes), `runtime::build` sweeps dead `<tddy_data_dir>` pointers, project-home `tddy-tools --mcp` completes MCP `initialize`, and shell-run `tddy-tools` via the per-session wrapper reaches only its own session
- [ ] While Session A holds a live pointer in `<tddy_data_dir>` (and even if a legacy live `.tddy/session.json` sits in the parent repo), Session B's `tddy-tools --mcp` never adopts Session A's `TDDY_REPO_DIR` (pre-allow denied for Session A's repo) or `notify` credentials
- [ ] `tddy-daemon` guard tests (`unbundle_tools_dependency_dropped`, `unbundle_endpoint`, `test_placement`, `fs_port`) remain green

## References

### Affected Features (Complete List)
- [Claude CLI Session](../claude-cli-session.md)
- [Project Concept](../project-concept.md)

### Related Documentation
- [2026-11-07 session pointer ownership](../../../dev/changesets/2026-11-07-session-pointer-ownership.md)
