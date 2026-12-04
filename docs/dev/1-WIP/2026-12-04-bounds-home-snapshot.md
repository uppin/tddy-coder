# Changeset: a session room over a folder that is not a git repository stops running git on it

**Date**: 2026-12-04
**Status**: 🚧 In Progress
**Type**: Bug Fix
**Complexity**: 3 — one crate (tddy-daemon-livekit), filesystem + git subprocess seam, poll-loop termination
**Streak**: `#bounds` 3/13 — `feature/bounds/home-snapshot`
**PR**: #1135 — https://github.com/uppin/tddy-coder/pull/1135
**Streak PRs**: n1 #1131 · n2 #1134 · n3 #1135 · n4 #1136 · n5 #1137 · n6 #1138 · n7 #1139 · n8 #1140 · n9 #1141 · n10 #1142 · n11 #1143 · n12 #1144 · n13 #1145 (n2 livekit-upgrade #1133 dropped 2026-12-04)

## Initial Discovery

[2026-12-04-bounds-home-snapshot-initial-discovery.md](./2026-12-04-bounds-home-snapshot-initial-discovery.md) — Exploration 1 § Gap 4 is the State A source.

## Prerequisites

| Entry | Verdict |
|---|---|
| `packages/tddy-daemon-livekit/docs/code-issues/oversized-file-session-room.md`, `complexity-session-room-git-output.md` | **⚠ DURING.** The check is a small function in a new module `checkout_probe.rs`; `measure` calls it. Shared-file conflict with n2, n11. |
| [2026-11-29-delete-path-worktree-removal-has-no-live-session-guard.md](../todo/2026-11-29-delete-path-worktree-removal-has-no-live-session-guard.md) | **ℹ Reference.** A plausible way a hosted room's home worktree is pruned under it; this node makes the room stop measuring, it does not add the guard. |

## Affected Packages

- **tddy-daemon-livekit**: `src/checkout_probe.rs` (new), `src/session_room.rs` (`LocalCheckout::measure`, `SessionRoomPoll::run`, `seed_uncommitted_state`)

## Related Feature Documentation

- PRD: [docs/ft/daemon/1-WIP/PRD-2026-12-04-bounds-home-snapshot.md](../../ft/daemon/1-WIP/PRD-2026-12-04-bounds-home-snapshot.md)
- [docs/ft/daemon/session-room.md](../../ft/daemon/session-room.md)

## Summary

`probe_checkout(fs, dir)` reads `.git` without a subprocess: missing (`NoGitDir`), a `gitdir:` file naming a
directory that does not exist (`MissingGitDir`), or a usable git dir (`Repository`).
`LocalCheckout::measure` returns `Measurement::NotARepository { reason }` for the first two, before any
git runs. The room still opens (with an empty snapshot) and its poll keeps tailing the session's activity
log, but stops measuring git and logs the reason once. `seed_uncommitted_state` stops retrying after an
absolute-git-dir failure.

## Background

2,915 ticks × 5 failing git commands on `.worktrees/<id>/homes/<id>` (2026-12-04). `measure` checks only
`is_dir()`; snapshot failures are "empty, try next tick" by design; `previous_wip_tree` is set only on
success so the seed retries every tick.

## Responsibility

- `tddy_daemon_livekit::checkout_probe::{probe_checkout, CheckoutProbe}` (`Repository`, `NoGitDir`, `MissingGitDir(PathBuf)`).
- `Measurement::NotARepository { reason }` and its handling at room open (open with an empty snapshot) and in the poll (skip git, keep tailing activity, log once).
- `LocalCheckout` made `pub` with `LocalCheckout::new(worktree_root, session_dir, git_timeout)` — the test seam.
- The seed's give-up rule.

## Boundaries

- No change to `snapshot_worktree_within` (tddy-worktree-service) or `GetWorktreeSnapshot`.
- No worktree repair, no deletion guard.

## Placement

**Streak:** `#bounds` — n3 of 13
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
**Concurrent with:** n1, n2, n4, n5, n6
**Blocks:** none.

The streak's real dependency edges (behaviour needs marked `⇒`):

    n1 ⇒ n7, n8, n9, n10, n11          n7 ⇒ n12, n13
    standalone: n2, n3, n4, n5, n6

## Scope

- [x] Probe
- [x] Measurement + poll stop
- [x] Seed give-up

## Technical Changes

### State A

- `session_room.rs:1946-1966` `LocalCheckout::measure`; `:2230-2290` `SessionRoomPoll::run`; `:2265-2271` `Gone` stops the loop; `:2283-2284` + `:2416-2456` seed; `:2449-2450` `previous_wip_tree` only on success.
- `tddy-worktree-service/src/worktree_measurement.rs:38-65` four git commands; `write_wip_tree_by :69-79` the fifth.
- `tddy-session-worktree/src/git_head.rs:86-101` `git_dir_of` (re-exported `tddy_core::git_head`) — does not check the gitdir exists.

### State B

- A room over a non-repo checkout runs zero git commands after its first measurement and logs one info line naming the path and the reason.

### Delta

- New module + tests; `session_room.rs` edits; new `tests/session_room_not_a_repository_acceptance.rs`.

## Implementation guide (for the implementer)

Written for an implementer who has not seen the planning. Fill the `// TODO(home-snapshot)` bodies; do
not rename or re-shape the surface. Build tight (`CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0
CARGO_PROFILE_TEST_DEBUG=0`), cargo through `./dev`. Tests:
`packages/tddy-daemon-livekit/tests/session_room_not_a_repository_acceptance.rs`.

1. **`probe_checkout`** — `packages/tddy-daemon-livekit/src/checkout_probe.rs`. `let dot_git =
   checkout.join(".git")`. If `fs.metadata(&dot_git)` fails with NotFound → `NoGitDir`. If it is a
   directory → `Repository`. If it is a file: read it, find the line starting `gitdir:`, trim, resolve a
   relative path against `checkout`; if that directory exists (`fs.metadata(..).is_dir()`, check
   `FsMetadata`'s API) → `Repository`, else `MissingGitDir(path)`. A `.git` file without a `gitdir:` line →
   `NoGitDir`. No subprocess. (`tddy_core::git_head::git_dir_of` in `tddy-session-worktree` parses the
   same file; reuse its parsing if it fits, but it does not check existence.)
2. **`LocalCheckout::measure`** — `packages/tddy-daemon-livekit/src/session_room.rs` (≈ line 1960). After
   the `is_dir()` check, call `probe_checkout(&tddy_fs::DiskFs, &self.worktree_root)`; on `NoGitDir` return
   `NotARepository { reason: format!("{} has no .git", root) }`, on `MissingGitDir(gitdir)` return
   `NotARepository { reason: format!("{}'s .git names {}, which does not exist (a pruned worktree)", root,
   gitdir) }`. Only `Repository` goes on to the git measurement. The probe is a file read, so it may stay on
   the async side; if you move it into the `spawn_blocking`, keep the order (probe before git).
3. **Room open** (≈ line 1316, `open_staged`): replace the contract's refusal with opening the room on
   `MeasuredWorktree { snapshot: WorktreeSnapshot::default(), attachments: attachment_basenames(..) }`
   (check `WorktreeSnapshot` implements `Default`; add it if not) and log the reason at `info` once.
4. **Poll** (`SessionRoomPoll::run`, ≈ line 2265): on the first `NotARepository`, log the reason at `info`
   and set a `not_a_repository: bool` field; while it is set, skip `self.source.measure()` entirely and
   run the activity part of the tick (`broadcast_new_activity`) the way a room with no checkout does
   (`attribution_target` already handles `worktree_root == None` — follow that path). Do not `return`:
   that would stop activity broadcasts for the session.
5. **Seed** (`seed_uncommitted_state`, ≈ line 2416): when `write_wip_tree_within` fails because there is no
   git dir, remember it (a field) and do not try again on later ticks.
6. **Gates** — `./dev cargo test -p tddy-daemon-livekit --test session_room_not_a_repository_acceptance`;
   `./test -p tddy-daemon-livekit`; `./dev cargo clippy --no-deps -p tddy-daemon-livekit --all-targets --
   -D warnings`; `./dev cargo fmt`.

Do **not**: change `snapshot_worktree_within` (tddy-worktree-service), `GetWorktreeSnapshot`, or the
`Gone` behaviour; repair or delete worktrees; grow `session_room.rs` beyond the arms and fields above
(over its file budget — `packages/tddy-daemon-livekit/docs/code-issues/oversized-file-session-room.md`).

## Implementation Milestones

- [x] Probe + unit tests
- [x] Poll handling + acceptance tests

## Testing Plan

Temp directories: a plain dir, a linked worktree whose `.git/worktrees/<name>` is removed, a real repo.
The poll is driven through its existing test seam (`worktree_activity.rs` harness) with a counting git
runner if one exists — otherwise by asserting the loop ends (`Measurement` sequence) — decide in pass 2.

## Acceptance Tests

**tddy-daemon-livekit** — `packages/tddy-daemon-livekit/tests/session_room_not_a_repository_acceptance.rs` (approved by the operator 2026-12-04)
- `a_plain_directory_is_measured_as_not_a_repository` — ❌ until implemented
- `a_worktree_whose_gitdir_was_pruned_is_not_a_repository_and_the_reason_names_the_gitdir` — ❌
- `a_real_repository_is_still_measured` — ✅ regression guard
- `a_directory_without_dot_git_probes_as_having_no_git_dir` — ❌
- `a_gitdir_file_naming_a_missing_directory_probes_as_that_missing_gitdir` — ❌
- `a_linked_worktree_with_its_gitdir_present_probes_as_a_repository` — ✅ regression guard

## Technical Debt & Production Readiness

- **Link revision (6h):** a non-repo checkout does **not** stop the poll the way `Gone` does — the poll is
  also the session's activity broadcaster, so stopping it would silence a project-home session's agent
  activity. It skips git and keeps tailing; the room opens with an empty snapshot rather than being
  refused. `LocalCheckout` is now `pub` with `new` as the test seam. Still standalone.
- **Shared-file note:** `session_room.rs` is also edited by n2 (#1134) and n11 (#1143).

## Refactoring Needed

### From /validate-changes

_(none yet)_

### From /validate-tests

Four warnings, all against the operator-approved acceptance file (indirect/loose assertions,
two untested probe edge cases, `_acceptance` file naming). Approved test bodies and the file name
were left exactly as approved; the two edge cases were covered instead by new unit tests in
`checkout_probe.rs` (`.git` file without a `gitdir:` line; relative `gitdir:`, present and missing).

### From /validate-prod-ready

No blockers. Two probe misclassification warnings, both fixed in `d5eb8d2ea`: an unreadable `.git`
file now probes `Repository` (git decides, as for other metadata errors), and the gitdir existence
check uses `metadata_follow` and only reports `MissingGitDir` on `NotFound`.

### From Phase B code-issues gate

`complexity-session-room-run` (79 lines on master) grew to 92 with this PR's poll arms. Two
engine `extract_method` attempts produced a non-compiling signature (tool defect); rolled back.
🔴 Stopped for an operator decision — see the run report.

### From /analyze-clean-code

_(none yet)_

## Validation Results

### /validate-changes

2026-12-04 (Phase A, on `99ceba861`): no gaps. Leak check clean — `origin/master..HEAD` holds only
this PR's three commits; standalone per `## Placement` (base `master`), so no stack gate applies.
Every Scope item has code behind it (`checkout_probe.rs` probe; `LocalCheckout::measure`,
`open_staged`, `SessionRoomPoll::run`, `seed_uncommitted_state` in `session_room.rs`); `## Boundaries`
respected (no change to `snapshot_worktree_within`, `GetWorktreeSnapshot`, or the `Gone` arm). Both
`Measurement` match sites handle `NotARepository`; no `TODO(home-snapshot)` remains in `src/`.
Scoped gate: `./test -p tddy-daemon-livekit` — 16 suites, 0 failed; clippy `--no-deps --all-targets
-D warnings` and `cargo fmt --check` clean. One info note: `probe_checkout` returns `Repository` on a
non-`NotFound` metadata error, preserving the pre-change "let git decide" behaviour for a checkout
whose `.git` cannot be stat'ed.

### /validate-tests

2026-12-04: 6 acceptance tests analyzed against fluent-tests — 0 critical, 4 warnings (see
Refactoring Needed). Names and coverage match the operator-approved list verbatim.

### /validate-prod-ready

2026-12-04: 0 blockers, 0 mock code, 0 TODO/FIXME added, 0 debug output. Two probe warnings
fixed in `d5eb8d2ea`. File-length gate: `session_room.rs` 2,771 → 2,655 production lines after the
engine-driven move of checkout measurement into `session_room::checkout_measurement` (`000b62538`;
`restructure verify`: every statement accounted for; comment count 982 = 982). CRAP analysis
(210 tests captured, 76.0% join): no finding in this PR's new code; `probe_checkout` and the moved
measurement functions score below the report's floor.

### /analyze-clean-code

_(not run)_

## Decisions & Trade-offs

- **Stop, don't slow down** — a checkout that is not a repo will not become one under a running room; a re-cut worktree reopens the room through the session path.

## TODO

- [x] Record initial discovery (`2026-12-04-bounds-home-snapshot-initial-discovery.md`)
- [x] Cross-check `packages/*/docs/code-issues/` and `docs/dev/todo/` for items this change touches (Step 2b)
- [x] Create/update PRD documentation
- [x] Create changeset (this document)
- [x] Create failing acceptance tests
- [x] Run acceptance tests (verify they fail)
- [x] USER REVIEW — acceptance tests
- [x] TDD Red — write failing unit/integration tests
- [x] TDD Green — implement with quality code
- [x] Update documentation with progress
- [x] Repeat Red→Green→Update cycle until feature complete
- [x] Run the touched packages' tests (`./test -p tddy-daemon-livekit`) — verify 100% pass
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
