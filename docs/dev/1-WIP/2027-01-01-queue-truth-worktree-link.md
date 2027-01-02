# Changeset: The worktree ↔ item link — an item records its worktree, its disk size and its cleanup state

**Date**: 2027-01-01
**Status**: 🚧 In Progress
**Type**: Feature
**Complexity**: 4 — several packages, a new source over the worktree service, a store-format addition
**Snapshot mode:** full
**Streak:** `#queue-truth` n10/12 — branch `feature/queue-truth/worktree-link`
**Implementer sizing:** [G] Sonnet · high · [W] Opus · low

## Affected Packages

- `tddy-changeset-format`
- `tddy-work-queue`
- `tddy-daemon`
- `tddy-workqueue-web`

## Related Feature Documentation

- PRD: [`PRD-2027-01-01-queue-truth-worktree-link.md`](../../ft/coder/1-WIP/PRD-2027-01-01-queue-truth-worktree-link.md)
- [`docs/ft/coder/pr-stacking.md`](../../ft/coder/pr-stacking.md) — the work queue product reference
- [`packages/tddy-session-activity/docs/session-notifications.md`](../../../packages/tddy-session-activity/docs/session-notifications.md) § Work-queue changes, § The pull-request watch
- Initial discovery: [`2027-01-01-queue-truth-worktree-link-initial-discovery.md`](2027-01-01-queue-truth-worktree-link-initial-discovery.md)

## Summary

An item records the worktree its session works in — host, path, size on disk, when measured — and its cleanup state (`in-use`, `dirty`, `unpushed`, `clean-and-pushed`, `removed`), synced through n1's door from the worktree service on session end, on the item's branch push and on a slow timer. The view shows size and state; the orchestrator reads which worktrees it may clean.

## Background

**Operator intent (2027-01-01):** the work queue becomes the single source of truth and the common
ground between the orchestrator agent and the operator. The orchestrator acts only through the queue
and learns of changes only from its activity events; the operator sees the live state in the queue
view; outside events sync into the daemon-side state, and each change fires an activity event and
refreshes the UI.

**State A for this node:**

- The queue stores no worktree; the engine finds one by branch at runtime (`tddy-work-queue/src/git_ops.rs:56`).
- Sizes and cleanup only in the worktree service (`ListWorktreesForProject`, `CalculateWorktreeSize`, `StreamWorktreeStats`).

**State B:**

- `WorkItem.worktree: Option<ItemWorktree>` and `worktree.state` signal.
- `src/state_sync/worktree_source.rs` over a `WorktreeFacts` port (filled by the daemon from the worktree service).

## Scope

- [ ] Model.
- [ ] Source + cleanup-state rule.
- [ ] View.
- [ ] Docs.

## File footprint

Every file this node is expected to create or edit, with the flat-deps allowlist rows whose cut
touches the same file (orchestrator's overlap list of 2027-01-01). Pass 2 and `/green` keep it
accurate; a file added later is added here.

| Path | Change | Overlapping flat-deps rows |
|---|---|---|
| `packages/tddy-changeset/format/src/changeset/work_queue.rs` | edit — `ItemWorktree` | none |
| `packages/tddy-work-queue/rules/src/worktree_state.rs` | new | none |
| `packages/tddy-work-queue/src/state_sync/worktree_source.rs` | new | none |
| `packages/tddy-work-queue/tests/worktree_link_acceptance.rs` | new | none |
| `packages/tddy-work-queue/api/state_sync.rs` | edit — `WorktreeRefresh` port, `WorktreeObservation` re-export | none |
| `packages/tddy-work-queue/src/state_sync/{mod.rs, worktree_source.rs}` | edit — the source, `AliveSessions`, `WorktreeRefreshedAfterLifecycle` | none |
| `packages/tddy-work-queue/tests/worktree_refresh_after_lifecycle.rs` | new | none |
| `packages/tddy-changeset/format/src/session_work_queue.rs` | edit — `SessionWorkQueues::list_all` | none |
| `packages/tddy-worktree-service/api/{mod.rs, worktree_changes.rs}` | edit / new — the `WorktreeChanges` port | none |
| `packages/tddy-worktree-service/src/{service.rs, service/host.rs, lib.rs, worktree_sizes.rs}` | edit — announce remove / clean / restore; `directory_size_bytes_best_effort` public | none |
| `packages/tddy-daemon/src/runtime/queue_sync/worktrees.rs` | new — `WorktreeFactsSource` over disk and git, the listener, the startup sweep | none |
| `packages/tddy-daemon/src/runtime/{queue_sync.rs, mount.rs, mount_host.rs, mount_host/open_shared.rs}` | edit — wiring | none |

## Responsibility

- Owns `ItemWorktree`, the cleanup-state rule and the worktree source.

## Boundaries

- Does not clean or delete a worktree (existing project-home worktree tools do; a queue-driven cleanup is a future enhancement).
- Does not hold readiness on disk (n6).

## Placement

**Streak:** `#queue-truth` — n10 of 12
**Unit:** stack `state-sync` — position 8 of 10 (n1 · n4 · n5 · n6 · n7 · n8 · n9 · **n10** · n11 · n12)
**Base:** `feature/queue-truth/operator-decisions` (n9)
**Snapshot mode:** full — the worktree builds Rust normally
**Why stacked:** stacked above n1: writes through n1's door.

## Dependencies

What each node this PR depends on delivers that this PR consumes. These surfaces are **theirs to
create**; implementing one here collides with the PR that owns it.

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| n1 `state-sync` | door | writes `worktree.*` | change the door |

## Draft PR contract

The **first push** of this PR (pass 2, commit 2) — never its deliverable. `/green` implements the same
surface in this PR.

- `ItemWorktree`, `WorktreeCleanup` and `WorkItem.worktree` (format); `tddy_work_queue_rules::worktree_state::{cleanup_state, cleanable, WorktreeObservation, WORKTREE_STATE_KEY}`; the `WorktreeFactsSource` port and `WorktreeFacts`; `QueueWorktreeSync::refresh` — bodies `TODO(worktree-link)`; the failing Rust tests. The daemon adapter over the worktree service and the web row are green's.

## Green wave

**Wave:** 2 of 3
**Greenable independently:** after n1 is green
**Concurrent with:** n4, n5, n6, n7, n8, n9 (wave 2)
**Blocks:** none
**Flat-deps gate:** none expected — tddy-work-queue, format, daemon runtime, web. Greenable as soon as n1 is green.

The streak's real dependency edges (behaviour needs marked `⇒`):

    n1 ⇒ n4, n5, n6, n7, n8, n9, n10   n4, n5 ⇒ n11   n6 ⇒ n12   (n2, n3: standalone)

## Acceptance tests (planned)

- **`an_items_worktree_size_and_state_are_recorded_when_its_session_ends`** — `packages/tddy-work-queue/tests/worktree_link_acceptance.rs`
  Facts fake: 21 GiB, clean and pushed → recorded; one change.
- **`a_worktree_with_unpushed_commits_is_not_cleanable`** — `packages/tddy-work-queue/rules/tests/worktree_state_unit.rs`
  State rule table.
- **`a_removed_worktree_is_recorded_as_removed`** — `packages/tddy-work-queue/tests/worktree_link_acceptance.rs`
  Facts report gone → `removed`.
- **`unchanged_facts_write_nothing`** — `packages/tddy-work-queue/tests/worktree_link_acceptance.rs`
  Timer re-read with same facts: no write.

## Green steps

1. Rebase onto n9's tip; n1 tests pass.
2. Rule + model.
3. Source + daemon adapter.
4. View.
5. Docs.
6. Run the scoped gates for every package in the footprint (`./test -p <pkg>`, `scripts/bazel-lint.sh //packages/<pkg>:all`; for web, the one `:component-<n>` group holding this node's spec) and say which packages were verified.
7. Update this changeset's `## File footprint` with any file the implementation added, then commit and push the milestone (`/green` pushes at every milestone).

## Decisions & Trade-offs

- **An unchanged re-read writes nothing, not even a new `measured_at_unix_ms`.** The slow timer would otherwise make every queue change on every tick. The measurement time moves only with the facts.
- **The cleanup state is a precedence rule: removed > in use > dirty > unpushed > clean-and-pushed.** Only clean-and-pushed is cleanable. One state per worktree keeps the orchestrator's cleanup read a single field.
- **The view is the existing signal chip.** `worktree.state` is a signal, and signals already render on the row (`WorkItemAnnotations`); no proto or web change. The size and state read as one chip text: *21 GiB · clean and pushed*.
- **No timer; events only** (orchestrator, 2027-01-02, following `QueuePrSync`): a worktree is read again when its session starts living or ends, when the worktree service removes, cleans or restores a checkout, and once at daemon start from the stored queues. The turns between start and end change nothing and read nothing. Worktree *creation* is not an event the worktree service emits (a session's setup cuts it), so a session starting to live stands for it. Nothing is read on a schedule, so a size grows unseen while a session works; it is measured again when the session ends. Deferred: [`docs/dev/todo/2027-01-02-worktree-size-growth-unseen-until-the-session-ends.md`](../todo/2027-01-02-worktree-size-growth-unseen-until-the-session-ends.md).
- **A Coder-target session's worktree is not recorded**: it lives on the target, not on this daemon's disk, and reading it as "missing" here would be wrong. Deferred: [`docs/dev/todo/2027-01-02-coder-target-worktrees-are-not-recorded-on-the-item.md`](../todo/2027-01-02-coder-target-worktrees-are-not-recorded-on-the-item.md).
- State only, no cleanup action (operator asked for size and cleanup state).
- Sizes re-measured on events + slow timer (size is expensive).

## TODO

- [x] Record initial discovery (`2027-01-01-queue-truth-worktree-link-initial-discovery.md`)
- [x] Cross-check `packages/*/docs/code-issues/` and `docs/dev/todo/` for items this change touches (Step 2b)
- [x] Create/update PRD documentation
- [x] Create changeset (this document)
- [ ] Create failing acceptance tests
- [ ] Run acceptance tests (verify they fail)
- [ ] Decision recorded — acceptance tests self-reviewed against this changeset
- [ ] TDD Red — write failing unit/integration tests
- [ ] TDD Green — implement with quality code
- [ ] Update documentation with progress
- [ ] Repeat Red→Green→Update cycle until feature complete
- [ ] Run the touched packages' tests (`./test -p {package}` per package) — verify 100% pass
- [ ] Validate changes (/validate-changes)
- [ ] Refactor issues from change validation
- [ ] Decision recorded — development complete
- [ ] Validate tests (/validate-tests)
- [ ] Refactor test issues
- [ ] Validate production readiness (/validate-prod-ready)
- [ ] Refactor production readiness issues
- [ ] Analyze code quality (/analyze-clean-code)
- [ ] Refactor code quality issues
- [ ] Final validation (/validate-changes)
- [ ] Linting and formatting (`scripts/bazel-lint.sh //packages/{package}:all`, `scripts/bazel-lint.sh --fix-format`)
- [ ] Decision recorded — scope developed, every gap decided: ready to wrap
