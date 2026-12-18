# Changeset: Daemon Startup Sweep of Dead-Owner Session Pointers

**Date**: 2026-12-15
**PR**: #1244
**Status**: 🚧 In Progress
**Type**: Bug Fix
**Complexity**: 3 — two crates (`tddy-agent-launch`, `tddy-daemon`), `runtime::build` integration test, filesystem port + liveness probe
**Snapshot mode:** full

## Initial Discovery

Full codebase exploration that grounded this plan: [initial-discovery.md](./2026-12-15-sweep-dead-pointers-initial-discovery.md).

State A below is distilled from that file. Do not duplicate grep traces or file dumps here.

## Responsibility

Own the daemon startup sweep of dead-owner session pointers under `<tddy_data_dir>`:
- `tddy_agent_launch::session_pointer_sweep::{sweep_stale_session_pointers, sweep_stale_session_pointers_on, StalePointerSweepReport}` — scan `<tddy_data_dir>/sessions/*/session.json` and `<tddy_data_dir>/headless/*/session.json` through `tddy_fs::Fs`, deleting only pointers whose `owner` is on this host and dead.
- Wiring call in `packages/tddy-daemon/src/runtime/last_run_sweep.rs` inside `sweep_what_the_last_run_left`.

## Boundaries

- Sweeps **only** `<tddy_data_dir>` (`sessions/` and `headless/`). Never scans or deletes files inside git repositories or worktrees (per operator decision).
- Does **not** modify `packages/tddy-daemon/src/runtime/mount_host.rs` (already over budget at 534 lines; it already calls `sweep_what_the_last_run_left`).
- Does **not** migrate session-pointer writers from repos to `<tddy_home>` (`n4`, `feature/session-isolation/home-session-pointer`, queue `n108`).
- Does **not** modify `sweep_headless_dirs_on` or `drop_old_project_stack_records_on` (`n5`, `feature/session-isolation/cross-session-isolation`, queue `n111`).

## Placement

**Streak:** `#session-isolation` — n2 of 5 (queue item `n109`)
**Unit:** stack `env-session-source` — position 2 of 4 (n1 · **n2** · n4 · n5)
**Base:** `feature/session-isolation/env-session-source` (n1, #1242)
**Snapshot mode:** full — modifies Rust crates (`tddy-agent-launch`, `tddy-daemon`)
**Why stacked:** Consumes `SESSION_POINTER_FILENAME` (`"session.json"`) published by `n1` (#1242), and sits below `n4` and `n5` in stack `env-session-source` so `n5`'s E2E isolation suite exercises the startup sweep together with `n1` and `n4`.

## Dependencies

What each node this PR depends on delivers that this PR consumes. These surfaces are **theirs to create**; implementing one here collides with the PR that owns it.

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| `n1` `env-session-source` (#1242) | `tddy_agent_backend::session_pointer::SESSION_POINTER_FILENAME` (`"session.json"`) | Names the per-session pointer filename under `<tddy_data_dir>/sessions/<id>/` and `<tddy_data_dir>/headless/<conv>/` | Implement `read_session_pointer{,_on}`, modify `session_source.rs`, or touch `tddy-tools` / `tddy-tools-cli` |

## Draft PR contract

First push (commit 2 of this PR, before `/green` implements the bodies):
- Published surface:
  - `tddy_agent_launch::session_pointer_sweep::{StalePointerSweepReport, sweep_stale_session_pointers, sweep_stale_session_pointers_on}` (stubbed `// TODO(n2): implement`).
  - Wiring call in `packages/tddy-daemon/src/runtime/last_run_sweep.rs` calling `sweep_stale_session_pointers(tddy_data_dir)`.
- Failing acceptance test in `packages/tddy-daemon/tests/startup_session_pointer_sweep.rs` (registered in `tests/test_placement.rs`) and failing unit tests in `packages/tddy-agent-launch/tests/session_pointer_sweep.rs`.

## Green wave

**Wave:** 1 of 3
**Greenable independently:** yes — consumes only the constant `SESSION_POINTER_FILENAME` from `n1` (parses `SessionPointer` directly with `serde_json` through `tddy_fs::Fs`, exercising none of `n1`'s runtime behaviour)
**Concurrent with:** n1 (`feature/session-isolation/env-session-source`), n3 (`feature/session-isolation/log-startup-refusal`)
**Blocks:** n5 (`feature/session-isolation/cross-session-isolation`)

The streak's real dependency edges (behaviour needs marked `⇒`):

    n1 ⇒ n4, n5      n1 → n2      n2 ⇒ n5      n4 ⇒ n5      (n3: standalone)

## Affected Packages

- **tddy-agent-launch**: [module-layout.md](../../../packages/tddy-agent-launch/docs/module-layout.md) — new `session_pointer_sweep` module
- **tddy-daemon**: [daemon-endpoint.md](../../../packages/tddy-daemon/docs/daemon-endpoint.md) — wire dead-owner session-pointer sweep in `runtime/last_run_sweep.rs`

## Related Feature Documentation

- [PRD-2026-12-15-sweep-dead-pointers.md](../../ft/daemon/1-WIP/PRD-2026-12-15-sweep-dead-pointers.md)

## Summary

Add a dead-owner session-pointer sweep over `<tddy_data_dir>/sessions/` and `<tddy_data_dir>/headless/` in `tddy-agent-launch` and invoke it during `tddy-daemon`'s `sweep_what_the_last_run_left` before the session host serves or resumes agents.

## Background

A hard-stopped daemon cannot run agent exit hooks, leaving behind local session pointer files owned by a dead daemon pid. Sweeping dead-owner pointers inside `<tddy_data_dir>` at startup guarantees no stale pointer survives a daemon restart while keeping git repositories completely untouched.

## Scope

- [ ] **Package Documentation**: Update `tddy-agent-launch` and `tddy-daemon` docs on wrap
- [ ] **Implementation**: Add `tddy_agent_launch::session_pointer_sweep` and wire it in `tddy-daemon/src/runtime/last_run_sweep.rs`
- [ ] **Testing**: All unit and acceptance tests passing, including `unbundle_endpoint`, `test_placement`, and `fs_port`
- [ ] **Integration**: `runtime::build` removes dead-owner pointers and preserves live/remote/ownerless/unparseable pointers
- [ ] **Technical Debt**: Production readiness gaps addressed
- [ ] **Code Quality**: Scoped clippy and rustfmt clean

## Technical Changes

### State A (Current)

- `packages/tddy-daemon/src/runtime/last_run_sweep.rs` runs `sweep_headless_files` and `drop_old_project_stack_records`, called from `mount_host.rs:276` before the `DaemonSessionHost` is mounted or serves RPCs.
- No startup sweep inspects or removes dead-owner `session.json` pointers.

### State B (Target)

- `packages/tddy-agent-launch/src/session_pointer_sweep.rs` exposes:
  - `pub struct StalePointerSweepReport { pub removed: Vec<PathBuf>, pub kept: Vec<PathBuf>, pub warnings: Vec<String> }`
  - `pub fn sweep_stale_session_pointers(tddy_data_dir: &Path) -> StalePointerSweepReport`
  - `pub fn sweep_stale_session_pointers_on(fs: &dyn tddy_fs::Fs, tddy_data_dir: &Path) -> StalePointerSweepReport`
  - Scans `<tddy_data_dir>/sessions/*` and `<tddy_data_dir>/headless/*` for `SESSION_POINTER_FILENAME` (`session.json`) (and `<session_dir>/context/session.json` for split sessions).
  - Removes a file if and only if it parses as `SessionPointer`, `pointer.owner` is `Some(owner)`, `owner.is_on_this_host()`, and `!owner.is_running()`.
  - Keeps live-owned, remote-host-owned, ownerless, and unparseable files; records warnings for unparseable files or I/O errors and continues scanning remaining directories.
- `packages/tddy-daemon/src/runtime/last_run_sweep.rs` invokes `sweep_stale_session_pointers(tddy_data_dir)` inside `sweep_what_the_last_run_left`, logging removed count (`info`) and any warnings (`warn`).

### Delta (What's Changing)

#### tddy-agent-launch
- **API**: Add `pub mod session_pointer_sweep;` in `src/lib.rs` with `StalePointerSweepReport`, `sweep_stale_session_pointers`, `sweep_stale_session_pointers_on`.
- **Tests**: Add `tests/session_pointer_sweep.rs`.

#### tddy-daemon
- **Wiring**: Call `tddy_agent_launch::session_pointer_sweep::sweep_stale_session_pointers(tddy_data_dir)` in `src/runtime/last_run_sweep.rs`.
- **Tests**: Add `tests/startup_session_pointer_sweep.rs` and register it in `tests/test_placement.rs` (`BELONGS_HERE`).

## Green Steps

1. Implement `sweep_stale_session_pointers_on` and `sweep_stale_session_pointers` in `packages/tddy-agent-launch/src/session_pointer_sweep.rs` scanning `<tddy_data_dir>/sessions/<id>/session.json`, `<tddy_data_dir>/sessions/<id>/context/session.json`, and `<tddy_data_dir>/headless/<conv>/session.json` via `tddy_fs::Fs`, removing only dead local-owner pointers and collecting `removed`, `kept`, and `warnings` without aborting on per-entry errors.
2. Wire `sweep_stale_session_pointers(tddy_data_dir)` into `sweep_what_the_last_run_left` in `packages/tddy-daemon/src/runtime/last_run_sweep.rs`, logging removed paths at `info` and warnings at `warn`.
3. Verify `tddy-daemon` guard suites (`unbundle_endpoint`, `test_placement`, `fs_port`) and run `./test -p tddy-agent-launch -p tddy-daemon` + `cargo clippy -p tddy-agent-launch -p tddy-daemon -- -D warnings` + `cargo fmt --all --check`.

## Implementation Milestones

- [ ] `session_pointer_sweep` unit/integration tests green in `tddy-agent-launch`
- [ ] `startup_session_pointer_sweep` acceptance test and daemon guard suites green in `tddy-daemon`

## Testing Plan

### Testing Strategy
- **Primary Test Level**: Integration acceptance test in `packages/tddy-daemon/tests/startup_session_pointer_sweep.rs` driving `tddy_daemon::runtime::build` over a seeded `tddy_data_dir` (same pattern as `startup_stack_migration_acceptance.rs`), paired with fast unit/filesystem-port tests in `packages/tddy-agent-launch/tests/session_pointer_sweep.rs`.

### Coverage Requirements
- [ ] Dead local-owner `session.json` under `sessions/<id>/`, `sessions/<id>/context/`, and `headless/<conv>/` is removed
- [ ] Live local-owner `session.json` is preserved
- [ ] Remote-host-owned `session.json` is preserved
- [ ] Ownerless `session.json` is preserved
- [ ] Corrupt JSON `session.json` is preserved with a warning, and sibling dead-owner pointers are still removed
- [ ] Missing `sessions/` or `headless/` directories succeed cleanly with empty report

## Acceptance Tests

### tddy-daemon
- [ ] **Integration**: `building_the_daemon_clears_dead_owner_session_pointers_and_keeps_live_ones` (`packages/tddy-daemon/tests/startup_session_pointer_sweep.rs`)

### tddy-agent-launch
- [ ] **Unit**: dead local owner removed across `sessions/`, `sessions/*/context/`, and `headless/`; live owner, remote-host owner, ownerless, and corrupt files kept (`packages/tddy-agent-launch/tests/session_pointer_sweep.rs`)

## Technical Debt & Production Readiness

*(Populated during development.)*

## Decisions & Trade-offs

- **Logic in `tddy-agent-launch`, wiring only in `tddy-daemon/src/runtime/last_run_sweep.rs`**: Respects `packages/tddy-daemon/AGENTS.md` and `unbundle_endpoint.rs`, and avoids touching oversized `mount_host.rs` (534 / 500 lines).
- **Sweep `<tddy_data_dir>` only (operator decision)**: Keeps git repositories untouched; legacy `<repo>/.tddy/session.json` files become inert once `n4` removes the upward walk.
- **Unparseable `session.json` preserved with warning**: Never deletes a file whose owner cannot be proven dead.

## Refactoring Needed

### From @validate-changes (Change Validation)
### From @validate-tests (Test Quality)
### From @prod-ready (Production Readiness)
### From @analyze-clean-code (Code Quality)

## Validation Results

*(Populated during validation.)*

## References

- [PRD-2026-12-15-sweep-dead-pointers.md](../../ft/daemon/1-WIP/PRD-2026-12-15-sweep-dead-pointers.md)
- [2026-11-07-session-pointer-ownership.md](../changesets/2026-11-07-session-pointer-ownership.md)

## TODO

- [x] Record initial discovery (`2026-12-15-sweep-dead-pointers-initial-discovery.md`)
- [x] Cross-check `packages/*/docs/code-issues/` and `docs/dev/todo/` for items this change touches (Step 2b)
- [x] Create/update PRD documentation
- [x] Create changeset (this document)
- [x] Create failing acceptance tests
- [x] Run acceptance tests (verify they fail)
- [x] USER REVIEW — acceptance tests (auto-approved by operator)
- [x] TDD Red — write failing unit/integration tests
- [ ] TDD Green — implement with quality code
- [ ] Update documentation with progress
- [ ] Repeat Red→Green→Update cycle until feature complete
- [ ] Run the touched packages' tests (`./test -p tddy-agent-launch -p tddy-daemon`) — verify 100% pass
- [ ] Validate changes (/validate-changes)
- [ ] Refactor issues from change validation
- [ ] USER REVIEW — development complete
- [ ] Validate tests (/validate-tests)
- [ ] Refactor test issues
- [ ] Validate production readiness (/validate-prod-ready)
- [ ] Refactor production readiness issues
- [ ] Analyze code quality (/analyze-clean-code)
- [ ] Refactor code quality issues
- [ ] Final validation (/validate-changes)
- [ ] Linting and formatting (`cargo clippy -p tddy-agent-launch -p tddy-daemon -- -D warnings`, `cargo fmt`)
- [ ] USER REVIEW — scope developed, every gap approved: ready to wrap
