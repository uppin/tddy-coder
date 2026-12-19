# Changeset: Cross-Session and Cross-Project Failure Isolation

**Date**: 2026-12-15
**PR**: #1247
**Status**: 🚧 In Progress
**Type**: Bug Fix
**Complexity**: 4 — spans 3 crates (`tddy-coding-subagent`, `tddy-changeset`, `tddy-daemon`), end-to-end multi-session / multi-project isolation tests over `runtime::build` + real `tddy-tools` binary
**Snapshot mode:** full

## Initial Discovery

Full codebase exploration that grounded this plan: [initial-discovery.md](./2026-12-15-cross-session-isolation-initial-discovery.md).

State A below is distilled from that file. Do not duplicate grep traces or file dumps here.

## Responsibility

Own cross-session and cross-project failure isolation at the whole-daemon boundary:
- Per-entry error isolation in `tddy_coding_subagent::launcher::sweep_headless_dirs_on` and `tddy_changeset::session_work_queue::drop_old_project_stack_records_on` so one failing session or project directory never aborts startup cleanup for other sessions or projects.
- End-to-end cross-session & cross-project isolation acceptance suite `packages/tddy-daemon/tests/session_isolation.rs` (registered in `tests/test_placement.rs`, invoking the real `tddy-tools` binary via `tddy-workspace-bins`) proving `n1` + `n2` + `n4` compose cleanly end to end.

## Boundaries

- Does **not** re-implement `--session-file` or env-first resolution (`n1`), the dead-owner pointer sweep (`n2`), startup refusal logging (`n3`), or `<tddy_home>` session pointers + `bin/tddy-tools` wrappers (`n4`).
- Does **not** add `tddy-tools` to `packages/tddy-daemon/Cargo.toml` (`unbundle_tools_dependency_dropped.rs` forbids it; uses `tddy-workspace-bins` instead).

## Placement

**Streak:** `#session-isolation` — n5 of 5 (queue item `n111`)
**Unit:** stack `env-session-source` — position 4 of 4 (n1 · n2 · n4 · **n5**)
**Base:** `feature/session-isolation/home-session-pointer` (n4, #1246)
**Snapshot mode:** full — modifies Rust crates (`tddy-coding-subagent`, `tddy-changeset`, `tddy-daemon`)
**Why stacked:** Depends on the runtime behaviour of `n1` (`n107`, #1242), `n2` (`n109`, #1244), and `n4` (`n108`, #1246) for its end-to-end cross-session and cross-project isolation acceptance tests.

## Dependencies

What each node this PR depends on delivers that this PR consumes. These surfaces are **theirs to create**; implementing one here collides with the PR that owns it.

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| `n1` `env-session-source` (#1242) | Env-first resolution & `--session-file` in `tddy-tools` / `tddy-tools-cli` | E2E tests launch `tddy-tools --mcp` with `TDDY_REMOTE_*` and verify no foreign `TDDY_REPO_DIR` / `notify` adoption | Touch `tddy-tools` or `tddy-tools-cli` |
| `n2` `sweep-dead-pointers` (#1244) | `sweep_stale_session_pointers` wired in `tddy-daemon/src/runtime/last_run_sweep.rs` | E2E tests run `runtime::build` over multi-session / multi-project data dirs and verify dead pointers are swept before agents resume | Touch `session_pointer_sweep.rs` or `last_run_sweep.rs` |
| `n4` `home-session-pointer` (#1246) | `<tddy_home>` `session.json`, `bin/tddy-tools` wrapper, removal of repo `.tddy/session.json` and upward walk | E2E tests use `write_session_tools_wrapper`, verify legacy `<repo>/.tddy/session.json` is ignored, and verify zero repo pointer writes | Touch `tddy-agent-backend`, `tddy-agent-launch`, `tddy-session-split`, or `tddy-session-lifecycle` |

## Draft PR contract

First push (commit 2 of this PR, before `/green` implements the bodies):
- `tddy-workspace-bins` added to `[dev-dependencies]` of `packages/tddy-daemon/Cargo.toml` and `session_isolation.rs` registered in `packages/tddy-daemon/tests/test_placement.rs`.
- Failing acceptance tests in `packages/tddy-daemon/tests/session_isolation.rs` plus failing per-entry failure-isolation unit tests in `packages/tddy-coding-subagent` and `packages/tddy-changeset`.

## Green wave

**Wave:** 3 of 3
**Greenable independently:** no — E2E acceptance suite exercises the live runtime behaviour of `n1` (`env-session-source`), `n2` (`sweep-dead-pointers`), and `n4` (`home-session-pointer`) together
**Concurrent with:** none (sole Wave 3 node)
**Blocks:** none

The streak's real dependency edges (behaviour needs marked `⇒`):

    n1 ⇒ n4, n5      n1 → n2      n2 ⇒ n5      n4 ⇒ n5      (n3: standalone)

## Affected Packages

- **tddy-coding-subagent**: [README.md](../../../packages/tddy-coding-subagent/README.md) — per-entry error isolation in `sweep_headless_dirs_on`
- **tddy-changeset**: [README.md](../../../packages/tddy-changeset/README.md) — per-entry error isolation in `drop_old_project_stack_records_on`
- **tddy-daemon**: [daemon-endpoint.md](../../../packages/tddy-daemon/docs/daemon-endpoint.md) — E2E cross-session & cross-project isolation test suite (`tests/session_isolation.rs`)

## Related Feature Documentation

- [PRD-2026-12-15-cross-session-isolation.md](../../ft/daemon/1-WIP/PRD-2026-12-15-cross-session-isolation.md)

## Summary

Isolate per-entry failures in the daemon's headless-dir and legacy-stack startup sweeps so one broken session or project cannot abort cleanup for the rest, and add an end-to-end cross-session / cross-project isolation test suite in `tddy-daemon` exercising `n1`, `n2`, and `n4` together.

## Background

Even with dead-owner pointer sweeping (`n2`), env-first resolution (`n1`), and `<tddy_home>` pointers (`n4`), `sweep_headless_dirs_on` and `drop_old_project_stack_records_on` still abort on the first per-entry I/O error (`?`). Fixing those loops and verifying the whole multi-project, multi-session Desktop-relaunch failure matrix end to end completes the streak's isolation guarantee.

## Scope

- [ ] **Package Documentation**: Update `tddy-coding-subagent`, `tddy-changeset`, and `tddy-daemon` docs on wrap
- [x] **Implementation**: Isolate per-entry errors in `sweep_headless_dirs_on` and `drop_old_project_stack_records_on`
- [x] **Testing**: Per-entry unit tests + E2E cross-session/cross-project isolation suite in `tddy-daemon/tests/session_isolation.rs` passing
- [x] **Integration**: `unbundle_tools_dependency_dropped`, `unbundle_endpoint`, `test_placement`, and `fs_port` green
- [ ] **Technical Debt**: Production readiness gaps addressed
- [x] **Code Quality**: Scoped clippy and rustfmt clean

## Technical Changes

### State A (Current)

- `sweep_headless_dirs_on` (`packages/tddy-coding-subagent/src/launcher.rs:157-184`) propagates `?` on any per-entry `read_to_string`, `remove_recorded_files_on`, or `remove_dir_all` error, skipping all remaining conversation directories.
- `drop_old_project_stack_records_on` (`packages/tddy-changeset/src/session_work_queue.rs:243-264`) propagates `?` on any per-project `remove_dir_all` error, skipping all remaining projects.
- No E2E test verifies multi-project / multi-session pointer isolation across `tddy_daemon::runtime::build` and the real `tddy-tools` binary.

### State B (Target)

- `sweep_headless_dirs_on`: logs a `log::warn!` and continues to the next entry when reading a single conversation's owner file or removing that conversation's files/dir fails (root `read_dir` error still returns `Err` when not `NotFound`).
- `drop_old_project_stack_records_on`: logs a `log::warn!` and continues to the next project when removing a single project's `stacks/` directory fails (root `read_dir` error still returns `Err` when not `NotFound`).
- `packages/tddy-daemon/tests/session_isolation.rs` verifies end-to-end across `runtime::build` and the `tddy-tools` binary:
  1. Multi-project Desktop relaunch recovery: dead pointers in Project A and Project B (plus a corrupt sibling session) are swept cleanly on `runtime::build`, while a live-owned sibling pointer is preserved.
  2. Project-home MCP server isolation: `tddy-tools --mcp` with `TDDY_REMOTE_*` running inside `<repo>/.worktrees/baker/homes/<id>` completes `initialize` despite a legacy dead/corrupt `.tddy/session.json` in `<repo>`, and never adopts a live `<repo>/.tddy/session.json`'s `TDDY_REPO_DIR` (verified via `approval_prompt` denying a write into `<repo>`).
  3. Per-session wrapper isolation: two sessions sharing one repo checkout each run their own `<session_dir>/bin/tddy-tools` wrapper and reach strictly their own socket without creating any `.tddy/session.json` in the repo.

### Delta (What's Changing)

#### tddy-coding-subagent
- **Implementation**: Catch per-entry I/O errors in `sweep_headless_dirs_on`, log `warn!`, and continue sweeping sibling entries.
- **Tests**: Unit test with an injected failing `tddy_fs::Fs` proving one failing conversation entry does not block sweeping a sibling conversation.

#### tddy-changeset
- **Implementation**: Catch per-project `remove_dir_all` errors in `drop_old_project_stack_records_on`, log `warn!`, and continue dropping sibling projects' `stacks/`.
- **Tests**: Unit test with an injected failing `tddy_fs::Fs` proving one failing project `stacks/` removal does not block dropping a sibling project's `stacks/`.

#### tddy-daemon
- **Dev-dependencies**: Add `tddy-workspace-bins = { path = "../tddy-workspace-bins" }` to `[dev-dependencies]` (internal workspace crate; does not name `tddy-tools`).
- **Tests**: Add `tests/session_isolation.rs` and register `"session_isolation.rs"` in `tests/test_placement.rs`.

## Green Steps

1. Rebase onto `n4` and confirm `n1`, `n2`, and `n4` are green at `HEAD`.
2. Update `sweep_headless_dirs_on` in `packages/tddy-coding-subagent/src/launcher.rs` to log a warning and continue when an individual conversation directory fails to read or remove, keeping top-level `read_dir` error propagation intact.
3. Update `drop_old_project_stack_records_on` in `packages/tddy-changeset/src/session_work_queue.rs` to log a warning and continue when an individual project's `stacks/` removal fails, keeping top-level `read_dir` error propagation intact.
4. Confirm all tests in `packages/tddy-daemon/tests/session_isolation.rs`, `packages/tddy-coding-subagent`, and `packages/tddy-changeset` pass (using `./test -p tddy-coding-subagent -p tddy-changeset -p tddy-daemon` — note `./test` prebuilds `tddy-tools` for `tddy-workspace-bins`).
5. Run `cargo clippy -p tddy-coding-subagent -p tddy-changeset -p tddy-daemon -- -D warnings` and `cargo fmt --all --check`.

## Implementation Milestones

- [x] Per-entry failure isolation green in `tddy-coding-subagent` and `tddy-changeset`
- [x] E2E cross-session & cross-project isolation suite green in `tddy-daemon`
- [x] Daemon guard tests (`unbundle_tools_dependency_dropped`, `unbundle_endpoint`, `test_placement`, `fs_port`) green

## Testing Plan

### Testing Strategy
- **Primary Test Level**: End-to-end integration tests in `packages/tddy-daemon/tests/session_isolation.rs` combining `tddy_daemon::runtime::build` with the real compiled `tddy-tools` binary (via `tddy-workspace-bins`), plus deterministic fake-`Fs` unit tests in `tddy-coding-subagent` and `tddy-changeset`.

### Coverage Requirements
- [x] Per-entry `Fs` failure in `sweep_headless_dirs_on` still sweeps healthy sibling headless conversations
- [x] Per-project `Fs` failure in `drop_old_project_stack_records_on` still drops healthy sibling project `stacks/`
- [x] Multi-project daemon restart sweeps dead pointers across projects while preserving live ones and tolerating a corrupt sibling pointer
- [x] Project-home `tddy-tools --mcp` completes handshake despite legacy dead/corrupt `.tddy/session.json` in parent repo and does not adopt a live parent pointer's `TDDY_REPO_DIR`
- [x] Two sessions sharing one repo each reach only their own socket through their `<session_dir>/bin/tddy-tools` wrapper with zero `.tddy/session.json` in the repo

## Acceptance Tests

### tddy-daemon
- [x] **E2E**: `daemon_restart_sweeps_dead_pointers_across_projects_despite_a_corrupt_sibling_and_keeps_live_sessions` (`packages/tddy-daemon/tests/session_isolation.rs`)
- [x] **E2E**: `project_home_mcp_server_is_isolated_from_dead_and_live_legacy_pointers_in_the_parent_repo` (`packages/tddy-daemon/tests/session_isolation.rs`)
- [x] **E2E**: `two_sessions_in_the_same_repo_reach_only_their_own_sockets_with_no_repo_pointer_files` (`packages/tddy-daemon/tests/session_isolation.rs`)

### tddy-coding-subagent
- [x] **Unit**: `a_failing_headless_conversation_directory_does_not_stop_sweeping_healthy_siblings` (`packages/tddy-coding-subagent/tests/headless_sweep_isolation.rs`)

### tddy-changeset
- [x] **Unit**: `a_failing_project_stacks_directory_does_not_stop_dropping_healthy_siblings` (`packages/tddy-changeset/tests/stack_drop_isolation.rs`)

## Technical Debt & Production Readiness

No temporary code, TODO/FIXME markers or fallbacks added. The two loops now trade a hard startup error for a logged warning per failed entry — the planned behaviour (State B).

## Decisions & Trade-offs

- **Invoke `tddy-tools` via `tddy-workspace-bins` in `tddy-daemon` tests**: Keeps `packages/tddy-daemon/Cargo.toml` free of any `tddy-tools` dependency (preserving `unbundle_tools_dependency_dropped.rs`) while testing the real compiled binary end to end.

## Refactoring Needed

### From @validate-changes (Change Validation)
### From @validate-tests (Test Quality)
### From @prod-ready (Production Readiness)
### From @analyze-clean-code (Code Quality)

## Validation Results

**/validate-changes — 2026-12-19** (base `origin/master` @ `5bdd4558d`, branch rebased; `origin/master..HEAD` = this PR's 3 commits only)

- **Risk summary:** Critical 0 · Warning 0 · Info 2
- **Stack gate:** base is `master` (n1 #1242, n2 #1244, n4 #1246 merged); leak check clean; diff touches only the 11 planned files.
- **Stack boundary:** Responsibility delivered; nothing from `## Dependencies` implemented (no change to `tddy-tools`, `tddy-tools-cli`, `tddy-agent-backend`, `tddy-agent-launch`, `session_pointer_sweep.rs`, `last_run_sweep.rs`); `tddy-daemon/Cargo.toml` gains only the `tddy-workspace-bins` dev-dependency.
- **Snapshot mode:** full (off).
- **Production code:** `sweep_headless_dirs_on` (`tddy-coding-subagent/src/launcher.rs`) and `drop_old_project_stack_records_on` (`tddy-changeset/src/session_work_queue.rs`) log `warn!` and continue on a per-entry error; a failed entry is neither returned as swept nor counted as dropped; the root `read_dir` error still propagates. No new dependency (`log` was already present).
- **Scoped tests (macOS):** `./test -p tddy-coding-subagent -p tddy-changeset` 389 passed / 0 failed. `./test -p tddy-daemon`: `session_isolation.rs` 3/3, `test_placement`, `unbundle_endpoint`, `unbundle_tools_dependency_dropped`, `fs_port`, `startup_session_pointer_sweep` green.
- **Info — pre-existing, not this PR:** `remote_managed_worktree_cross_host_acceptance` fails 7/15 locally under the full parallel run (`ListEligibleDaemons: Unauthenticated "invalid or expired session"` at `tddy-session-lifecycle/src/test_util.rs:491`, a path that reads no filesystem); the same test passes alone (`a_worktree_failure_on_the_codebase_daemon_leaves_no_session_behind`, 18 s). Load-dependent on this Mac; this PR changes no code it reaches.
- **Info — local lint noise:** scoped clippy `-D warnings` stops on the known `tddy-session-activity/src/session_deletion.rs:10` unused import (host-only; CI does not flag it); without `-D`, no warning in the three touched packages. `cargo fmt --all --check` clean.

## References

- [PRD-2026-12-15-cross-session-isolation.md](../../ft/daemon/1-WIP/PRD-2026-12-15-cross-session-isolation.md)
- [2026-11-07-session-pointer-ownership.md](../changesets/2026-11-07-session-pointer-ownership.md)

## TODO

- [x] Record initial discovery (`2026-12-15-cross-session-isolation-initial-discovery.md`)
- [x] Cross-check `packages/*/docs/code-issues/` and `docs/dev/todo/` for items this change touches (Step 2b)
- [x] Create/update PRD documentation
- [x] Create changeset (this document)
- [x] Create failing acceptance tests
- [x] Run acceptance tests (verify they fail)
- [x] USER REVIEW — acceptance tests (auto-approved by operator)
- [x] TDD Red — write failing unit/integration tests
- [x] TDD Green — implement with quality code
- [ ] Update documentation with progress
- [ ] Repeat Red→Green→Update cycle until feature complete
- [ ] Run the touched packages' tests (`./test -p tddy-coding-subagent -p tddy-changeset -p tddy-daemon`) — verify 100% pass
- [x] Validate changes (/validate-changes)
- [x] Refactor issues from change validation
- [ ] USER REVIEW — development complete
- [ ] Validate tests (/validate-tests)
- [ ] Refactor test issues
- [ ] Validate production readiness (/validate-prod-ready)
- [ ] Refactor production readiness issues
- [ ] Analyze code quality (/analyze-clean-code)
- [ ] Refactor code quality issues
- [ ] Final validation (/validate-changes)
- [ ] Linting and formatting (`cargo clippy -p tddy-coding-subagent -p tddy-changeset -p tddy-daemon -- -D warnings`, `cargo fmt`)
- [ ] USER REVIEW — scope developed, every gap approved: ready to wrap
