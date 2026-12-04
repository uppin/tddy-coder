# Changeset: A group follows its gh stack — upstream changes applied and announced

**Date**: 2026-12-03
**Status**: 🚧 In Progress
**Type**: Feature
**PR**: [#1110](https://github.com/uppin/tddy-coder/pull/1110)
**Complexity**: 4 — six crates (github-inbox, work-queue, daemon-rpc, session-activity, session-lifecycle, tool-engine), a background writer with keep-alive and restart semantics, a new inbox row kind with its own poll cadence

## Initial Discovery

[2026-12-03-work-item-group-stack-follow-initial-discovery.md](./2026-12-03-work-item-group-stack-follow-initial-discovery.md)

## Prerequisites

### ⚠ DURING — The trunk watch reads github.com only — [`2026-11-21-trunk-watch-reads-github-com-only.md`](../todo/2026-11-21-trunk-watch-reads-github-com-only.md)

Stack rows use the same `owner_repo_from_remote_url` and API base, so an Enterprise repository's
stacks are not followed either. Recorded, not fixed.

### ⚠ DURING — The GitHub inbox reads a repository with the last-registered project's credential — [`2026-11-22-github-inbox-reads-a-repository-with-one-projects-credential.md`](../todo/2026-11-22-github-inbox-reads-a-repository-with-one-projects-credential.md)

Stack rows are read through the same reader. Recorded, not fixed.

### ℹ Related — `#pr-groups` 3/5

On a vault-backed daemon the follower reads nothing until 3/5 lands. The tests inject the inbox's
readers.

## Affected Packages

- **tddy-github-inbox**: [README.md](../../../packages/tddy-github-inbox/README.md) — `RowKey::Stack`, `RowValue::Stack`, `EventKind::Stack`, `paths::stack`, `GithubInbox::stack`, a watched-stacks poll list and its `Pacing` due time
- **tddy-work-queue**: new `item_ops/group_stack_sync.rs` — `stack_change`, `apply_stack_change` (n1's `item_ops/groups.rs` is not edited)
- **tddy-github**: `stacks.rs` (n1's) — the parser is reused; nothing new is owned here unless pass 2 finds the inbox needs a raw-body parse entry point
- **tddy-daemon-rpc**: `work_queue/stack_follow.rs` (follower, sibling of `schedule_watch.rs`), `exec_tool/work_queue_tools/ops.rs` (sync tool), `work_queue/move_activity.rs` (publish)
- **tddy-session-activity**: `work_queue_activity.rs` — `WorkQueueChange::GroupStackChanged`
- **tddy-session-lifecycle**: `svc_pr_watch_wiring.rs::announced_pr` — the new row in its exhaustive match
- **tddy-tool-engine**: `work_group_tools.rs` — `work_group_sync_stack`

## Related Feature Documentation

- [PRD-2026-12-03-work-item-group-stack-follow.md](../../ft/coder/1-WIP/PRD-2026-12-03-work-item-group-stack-follow.md)

## Summary

The inbox watches registered stacks of grouped work. A follower per queue applies upstream
membership changes to the group, publishes a `GroupStackChanged` queue activity and sets a
`stack-sync` badge. `work_group_sync_stack` forces a re-read.

## Background

See the PRD and discovery exploration 5. The events feed carries no stack event, so stack rows need
their own poll list, as pending checks have. The background queue writer pattern is
`schedule_watch.rs`.

## Responsibility

- **Inbox.**
  - The stack row and its event kind.
  - `GithubInbox::stack(repo, number) -> Result<Cached<GithubStack>, InboxError>`.
  - `GithubInbox::watch_stack(repo, number, now_unix_ms)`, which keeps the row on the stack poll
    list while a subscriber holds the returned guard, anchoring the stack cadence at `now_unix_ms`.
  - A stack poll cadence (60 s, paused below the quota floor) that revalidates watched stack rows
    with their ETag and `announce_changed`s a changed one.
- **Diff + apply.**
  - `tddy_work_queue::item_ops::group_stack_sync::stack_change(group_stack, github_stack) -> StackChange
    { added, removed, reordered, gone }`, which is pure.
  - `apply_stack_change(queue, group_id, stack_index, change, adopt)`, built on n1's
    `add_member` / `remove_member` / `move_member`.
- **Follower** (`tddy-daemon-rpc/src/work_queue/stack_follow.rs`):
  - `ensure_follower(queue)` keeps one follower per queue while a group stack has a number, and
    `reattach_stack_followers()` restores them at daemon start.
  - Each one applies changes on stack events and once on start, writes through
    `WorkQueueStore::update`, publishes `WorkQueueChange::GroupStackChanged`, and sets the group's
    `stack-sync` badge.
- **Activity.** `WorkQueueChange::GroupStackChanged { group_id, stack_number, added, removed,
  reordered, gone }` and its `describe` arm.
- **Tool.** `work_group_sync_stack { group_id }` (owner) returns the change reports.

## Boundaries

- Membership ops themselves are n1's. This node calls them and never re-implements them.
- No web change. The badge renders through the existing badge UI.
- No new watch kind. The event is a `WorkQueueChange` variant (see Decisions).
- Nothing is written to GitHub.

## Placement

**Streak:** `#pr-groups` — n4 of 5
**Unit:** stack `group-model` — position 3 of 4 (n1 · n2 · **n4** · n5)
**Base:** `feature/pr-groups/group-rows` (n2, #1108)
**Why stacked:** it consumes n1's model, membership ops and `GithubStack`. It sits above n2 only
because the stack is linear: n2 and n4 are independent siblings, flattened (see Decisions).

## Dependencies

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| `n1` group-model (#1107) | `WorkItemGroup` / `GroupStack` / `member_of`; `item_ops::groups::{add_member, remove_member, move_member, member_for_pull}`; `tddy_github::stacks::{GithubStack, parse_stack}`; `work_group_tools.rs` with its `WorkGroupOp` | applies diffs through the ops; parses stack bodies with `parse_stack`; adds one tool to the module | change membership rules, the model or the stack parser |
| `n2` group-rows (#1108) | nothing consumed | — (linear-stack predecessor only) | touch the web |

## Draft PR contract

The first push carries:

- the inbox surface (`RowKey::Stack`, `EventKind::Stack`, `GithubInbox::{stack, watch_stack}`);
- `stack_change` / `apply_stack_change` signatures;
- the `GroupStackChanged` variant, the follower module's public entry points and the tool def;
- the failing tests.

## Green wave

**Wave:** 2 of 2
**Greenable independently:** after n1 is green. `apply_stack_change` and the follower tests exercise
n1's membership ops for real (a behaviour need).
**Concurrent with:** n5.
**Blocks:** nothing (n5 is above it only for linearity).

    n1 ⇒ n2, n4, n5      n2 ⇒ n5      (n3: standalone)

## Scope

- [ ] Inbox stack row, event, poll cadence
- [ ] Pure diff + apply
- [ ] Follower: keep-alive, start, restart reattach
- [ ] Activity variant + publish
- [ ] `stack-sync` badge
- [ ] Sync tool

## Technical Changes

### State A (Current)

See discovery exploration 5:

- `RowKey` and `EventKind` have no stack variant.
- The feed's cadences are events, pending checks and the updated-pulls sweep.
- `schedule_watch.rs` is the only background queue writer, and it lives only while schedules are
  armed.

### State B (Target)

A grouped registered stack is followed while the queue has one. Upstream changes land in the queue
within a minute and are announced once.

### Delta (What's Changing)

See Responsibility.

## Acceptance Tests

### tddy-github-inbox

- `tests/stack_rows_acceptance.rs`:
  - `a_stack_reads_into_its_pulls_bottom_first`
  - `a_watched_stack_is_revalidated_with_its_etag_on_the_stack_cadence`
  - `a_changed_stack_is_announced_once_and_an_unchanged_one_never`
  - `an_unwatched_stack_is_not_polled`

### tddy-session-activity

- `tests/group_stack_changed_activity.rs`:
  - `a_followed_stack_change_wakes_no_one`
  - `a_followed_stack_change_is_described_with_the_stack_and_the_prs_in_and_out`

### tddy-work-queue

- `tests/group_stack_change_unit.rs`:
  - `a_pr_added_upstream_is_reported_at_its_position`
  - `a_pr_removed_upstream_is_reported_removed`
  - `a_reordered_stack_is_reported_reordered_and_an_unchanged_one_is_empty`
  - `applying_a_change_adds_new_prs_reuses_existing_items_and_detaches_removed_ones`
  - `a_gone_stack_keeps_its_members_and_forgets_its_number`
  - `the_follower_watches_every_numbered_stack_of_every_group`
  - `the_stack_sync_badge_names_the_stack_and_the_prs_in_and_out`

### tddy-daemon-rpc

- `tests/group_stack_follow_acceptance.rs` (written in pass 2):
  - `work_group_sync_stack_applies_a_pending_change_and_returns_the_report`
  - `an_unchanged_stack_answers_no_change_and_sets_no_badge`
- **Written by green, not in the contract** (the background follower has no public surface to
  compile against yet; its module is internal to the daemon): `src/work_queue/stack_follow.rs` unit
  tests `an_upstream_stack_change_is_applied_to_the_group_without_a_tool_call`,
  `each_applied_change_publishes_one_group_stack_changed_activity_and_sets_the_badge`,
  `the_follower_is_reattached_at_daemon_start_and_stops_when_no_group_stack_is_registered` — the
  follower is driven by a scripted inbox stepped with injected time, over a temp `WorkQueueStore`.

## Testing Plan

- The inbox is tested with its scripted GitHub (`paths.rs` is the shared path table) and injected
  time (`step(now)`).
- The diff is pure unit tests.
- The follower runs over a real `WorkQueueStore` in a temp dir, a scripted inbox, and a recording
  notification bus.

## Technical Debt & Production Readiness

_(populated during development)_

## Red-phase notes (2026-12-03)

- Surface: inbox `EventKind::Stack`, `RowKey::Stack`, `GithubInbox::{stack, watch_stack}`,
  `StackWatch` (Drop), `STACK_POLL_INTERVAL_MS`, `paths::stack`; the stack row's parse arm is real
  (one line over n1's `parse_stack`). `item_ops::group_stack_sync::{StackChange, stack_change,
  apply_stack_change, stack_sync_badge_text, followed_stacks}` (a new module; n1's `groups.rs` is not
  edited). `WorkQueueChange::GroupStackChanged`, `Actor::StackFollower`. `WorkGroupOp::SyncStack` and
  `work_group_sync_stack` (added to every tool-offering list).
- Green also adds the `SyncStack` arm to n1's `work_group_op_of` and `group_op_through_inbox`, after
  n1's green lands.
- Every new test fails on an n4 `unimplemented!`/stub **or** on n1's (`parse_stack`, membership ops)
  — the behaviour need on n1 this node's wave records.

## Decisions & Trade-offs

- **Auto-apply** (operator, 2026-12-03), with the event as the record. The badge keeps the last
  change visible.
- **The event is a `WorkQueueChange` variant, not a new watch kind.** `work_queue_activity.rs` says
  every queue event is one. A new kind would touch about 10 places for no gain.
- **Flattened with n2.** n2 and n4 are independent. n4 sits above n2 only because `gh stack` is
  linear, so n4 cannot merge before n2. n2 is wave 1 (surface-only on n1) and n4 wave 2, so the line stays non-decreasing.
- **The poll cadence is 60 s.** The events feed's default cadence is 60 s, and stack changes are
  rare. The cadence is anchored at the watch: the first revalidation runs one interval after
  `watch_stack` is taken, not at the first step that sees the watch — the acceptance pair
  (`a_watched_stack_is_revalidated_with_its_etag_on_the_stack_cadence`,
  `a_changed_stack_is_announced_once_and_an_unchanged_one_never`) pins exactly that, and the red
  phase's "revalidates at once" note was wrong. The inbox has no clock of its own — every time
  arrives through `step(now)` — so `watch_stack(repo, number, now_unix_ms)` carries the frame's
  now: the real clock in production, the injected frame's in tests. A last watch dropped clears
  the cadence, so a later watch anchors fresh.

## Refactoring Needed

### From @red (TDD Red Phase)
### From @validate-changes (Change Validation)

## Validation Results

### Change Validation (@validate-changes)
### Test Validation (@validate-tests)

## TODO

- [x] Record initial discovery (`2026-12-03-work-item-group-stack-follow-initial-discovery.md`)
- [x] Cross-check `packages/*/docs/code-issues/` and `docs/dev/todo/` for items this change touches (Step 2b)
- [x] Create/update PRD documentation
- [x] Create changeset (this document)
- [x] Create failing acceptance tests
- [x] Run acceptance tests (verify they fail)
- [x] USER REVIEW — acceptance tests
- [x] TDD Red — write failing unit/integration tests
- [ ] TDD Green — implement with quality code
- [ ] Run the touched packages' tests (`./test -p {package}` per package) — verify 100% pass
- [ ] Validate changes (/validate-changes)
- [ ] Wrap docs (/pr-wrap)
