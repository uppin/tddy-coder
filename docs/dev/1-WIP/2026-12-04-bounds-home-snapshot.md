# Changeset: a session room over a folder that is not a git repository stops running git on it

**Date**: 2026-12-04
**Status**: 🚧 In Progress
**Type**: Bug Fix
**Complexity**: 3 — one crate (tddy-daemon-livekit), filesystem + git subprocess seam, poll-loop termination
**Streak**: `#bounds` 4/14 — `feature/bounds/home-snapshot`

## Initial Discovery

[2026-12-04-bounds-home-snapshot-initial-discovery.md](./2026-12-04-bounds-home-snapshot-initial-discovery.md) — Exploration 1 § Gap 4 is the State A source.

## Prerequisites

| Entry | Verdict |
|---|---|
| `packages/tddy-daemon-livekit/docs/code-issues/oversized-file-session-room.md`, `complexity-session-room-git-output.md` | **⚠ DURING.** The check is a small function in a new module `checkout_probe.rs`; `measure` calls it. Shared-file conflict with n2, n3, n12. |
| [2026-11-29-delete-path-worktree-removal-has-no-live-session-guard.md](../todo/2026-11-29-delete-path-worktree-removal-has-no-live-session-guard.md) | **ℹ Reference.** A plausible way a hosted room's home worktree is pruned under it; this node makes the room stop measuring, it does not add the guard. |

## Affected Packages

- **tddy-daemon-livekit**: `src/checkout_probe.rs` (new), `src/session_room.rs` (`LocalCheckout::measure`, `SessionRoomPoll::run`, `seed_uncommitted_state`)

## Related Feature Documentation

- PRD: [docs/ft/daemon/1-WIP/PRD-2026-12-04-bounds-home-snapshot.md](../../ft/daemon/1-WIP/PRD-2026-12-04-bounds-home-snapshot.md)
- [docs/ft/daemon/session-room.md](../../ft/daemon/session-room.md)

## Summary

`probe_checkout(dir)` reads `.git` without a subprocess: missing, a `gitdir:` file naming a directory that
does not exist, or a valid git dir. `LocalCheckout::measure` returns `Measurement::NotARepository { reason }`
for the first two; the poll logs it once and stops measuring git (as it does for `Gone`).
`seed_uncommitted_state` stops retrying after an absolute-git-dir failure.

## Background

2,915 ticks × 5 failing git commands on `.worktrees/<id>/homes/<id>` (2026-12-04). `measure` checks only
`is_dir()`; snapshot failures are "empty, try next tick" by design; `previous_wip_tree` is set only on
success so the seed retries every tick.

## Responsibility

- `tddy_daemon_livekit::checkout_probe::{probe_checkout, CheckoutProbe}`.
- `Measurement::NotARepository` and the poll's handling of it.
- The seed's give-up rule.

## Boundaries

- No change to `snapshot_worktree_within` (tddy-worktree-service) or `GetWorktreeSnapshot`.
- No worktree repair, no deletion guard.

## Placement

**Streak:** `#bounds` — n4 of 14
**Unit:** standalone
**Base:** `master`
**Why standalone:** depends on no node of the streak, and no node depends on it.

## Dependencies

None — standalone. Nothing in this PR is another node's surface.

## Draft PR contract

First push: `probe_checkout` returning `Valid` always (`// TODO(home-snapshot): implement`), the new
`Measurement` variant handled as `Taken` by the poll, and the failing tests.

## Green wave

**Wave:** 1 of 3
**Greenable independently:** yes — its tests make their own temp directories and repositories.
**Concurrent with:** n1, n2, n3, n5, n6, n7
**Blocks:** none.

The streak's real dependency edges (behaviour needs marked `⇒`):

    n1 ⇒ n8, n9, n10, n11, n12          n2 ⇒ n11, n12, n14
    n8 ⇒ n13, n14
    standalone: n3, n4, n5, n6, n7

## Scope

- [ ] Probe
- [ ] Measurement + poll stop
- [ ] Seed give-up

## Technical Changes

### State A

- `session_room.rs:1946-1966` `LocalCheckout::measure`; `:2230-2290` `SessionRoomPoll::run`; `:2265-2271` `Gone` stops the loop; `:2283-2284` + `:2416-2456` seed; `:2449-2450` `previous_wip_tree` only on success.
- `tddy-worktree-service/src/worktree_measurement.rs:38-65` four git commands; `write_wip_tree_by :69-79` the fifth.
- `tddy-session-worktree/src/git_head.rs:86-101` `git_dir_of` (re-exported `tddy_core::git_head`) — does not check the gitdir exists.

### State B

- A room over a non-repo checkout runs zero git commands after its first measurement and logs one info line naming the path and the reason.

### Delta

- New module + tests; `session_room.rs` edits; new `tests/session_room_not_a_repository_acceptance.rs`.

## Implementation Milestones

- [ ] Probe + unit tests
- [ ] Poll handling + acceptance tests

## Testing Plan

Temp directories: a plain dir, a linked worktree whose `.git/worktrees/<name>` is removed, a real repo.
The poll is driven through its existing test seam (`worktree_activity.rs` harness) with a counting git
runner if one exists — otherwise by asserting the loop ends (`Measurement` sequence) — decide in pass 2.

## Acceptance Tests

**tddy-daemon-livekit** — `packages/tddy-daemon-livekit/tests/session_room_not_a_repository_acceptance.rs`
- `a_room_over_a_plain_directory_measures_it_once_as_not_a_repository_and_stops`
- `a_room_over_a_worktree_whose_gitdir_was_pruned_names_the_missing_gitdir`
- `a_room_over_a_real_repository_keeps_measuring_and_announcing_changes`

**tddy-daemon-livekit** — `packages/tddy-daemon-livekit/src/checkout_probe.rs` (unit)
- `a_directory_without_dot_git_is_not_a_repository`
- `a_gitdir_file_naming_a_missing_directory_is_not_a_repository`
- `a_linked_worktree_with_its_gitdir_present_is_valid`

## Technical Debt & Production Readiness

_(populated during development)_

## Refactoring Needed

### From /validate-changes

_(none yet)_

### From /validate-tests

_(none yet)_

### From /validate-prod-ready

_(none yet)_

### From /analyze-clean-code

_(none yet)_

## Validation Results

### /validate-changes

_(not run)_

### /validate-tests

_(not run)_

### /validate-prod-ready

_(not run)_

### /analyze-clean-code

_(not run)_

## Decisions & Trade-offs

- **Stop, don't slow down** — a checkout that is not a repo will not become one under a running room; a re-cut worktree reopens the room through the session path.

## TODO

- [x] Record initial discovery (`2026-12-04-bounds-home-snapshot-initial-discovery.md`)
- [x] Cross-check `packages/*/docs/code-issues/` and `docs/dev/todo/` for items this change touches (Step 2b)
- [x] Create/update PRD documentation
- [x] Create changeset (this document)
- [ ] Create failing acceptance tests
- [ ] Run acceptance tests (verify they fail)
- [ ] USER REVIEW — acceptance tests
- [ ] TDD Red — write failing unit/integration tests
- [ ] TDD Green — implement with quality code
- [ ] Update documentation with progress
- [ ] Repeat Red→Green→Update cycle until feature complete
- [ ] Run the touched packages' tests (`./test -p tddy-daemon-livekit`) — verify 100% pass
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
- [ ] Linting and formatting (`cargo clippy -p tddy-daemon-livekit -- -D warnings`, `cargo fmt --all --check`)
- [ ] USER REVIEW — scope developed, every gap approved: ready to wrap
