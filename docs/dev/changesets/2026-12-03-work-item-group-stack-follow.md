# 2026-12-03 — Work item group stack follow: upstream changes applied and announced

**Type:** Feature
**Stack:** `#pr-groups` 4/5 of 5 — [PR #1110](https://github.com/uppin/tddy-coder/pull/1110) on n1 group-model (#1107), the stack root (`#1112`); n2 group rows (#1108) and n3 trunk-watch vaults (#1109, standalone) precede it in the line; n5 group session (#1111) builds on it.

While a group holds a registered GitHub stack, the daemon follows it: one **stack follower** per
queue (re-attached at daemon start), the GitHub inbox watching each followed stack on its own
60-second cadence — the events feed carries no stack event — and every upstream membership change
applied to the group through n1's membership ops and announced once.

- **Inbox** (`tddy-github-inbox`): the stack row (`RowKey::Stack`, `EventKind::Stack`,
  `GithubInbox::stack`), `watch_stack(repo, number, now)` — a `StackWatch` guard keeping the row on
  the stack poll list while held, the cadence anchored one interval after `now` — and the cadence
  itself (60 s, paused below the quota floor): each watched stack is revalidated with its stored
  ETag, a change is announced once, a `304` costs nothing, and dropping the last watch clears the
  cadence.
- **Diff + apply** (`tddy-work-queue`, new `item_ops/group_stack_sync.rs`): `stack_change` — pure —
  reports `added` (with GitHub positions), `removed`, `reordered` and `gone`;
  `apply_stack_change` applies it through `groups::{add_member, remove_member, move_member}` —
  never editing the group directly; `stack_sync_badge_text` and `followed_stacks` serve the badge
  and the follower's scan.
- **Follower** (`tddy-daemon-rpc`, new `work_queue/stack_follow.rs`, sibling of
  `schedule_watch.rs`): `ensure_follower` keeps one follower per queue while a group stack has a
  number; `reattach_stack_followers` restores them at daemon start; each applies changes on stack
  events and once on start, writes through `WorkQueueStore::update`, publishes
  `WorkQueueChange::GroupStackChanged` and sets the `stack-sync` badge. The `work_group_sync_stack`
  tool (owner-only) forces the same sync through the tool's GitHub, and a registration or sync
  keeps a follower on the queue from then on.
- **Activity** (`tddy-session-activity`): the `GroupStackChanged` variant and its `describe` arm;
  a `StackFollower` change wakes no one.
- Wiring only in `tddy-tool-engine` (the `WorkGroupOp::SyncStack` parse), `tddy-session-lifecycle`
  (the new row in the PR-watch match), and `tddy-daemon` (the daemon-start re-attach).

Package entries: [`tddy-github-inbox`](../../packages/tddy-github-inbox/docs/changesets/2026-12-03-work-item-group-stack-follow.md), [`tddy-work-queue`](../../packages/tddy-work-queue/docs/changesets/2026-12-03-work-item-group-stack-follow.md), [`tddy-daemon-rpc`](../../packages/tddy-daemon-rpc/docs/changesets/2026-12-03-work-item-group-stack-follow.md), [`tddy-session-activity`](../../packages/tddy-session-activity/docs/changesets/2026-12-03-work-item-group-stack-follow.md), [`tddy-tool-engine`](../../packages/tddy-tool-engine/docs/changesets/2026-12-03-work-item-group-stack-follow.md).

Feature doc: [pr-stacking.md § Work item groups](../../docs/ft/coder/pr-stacking.md#work-item-groups).

**Decisions** (from the changeset): auto-apply, with the event as the record and the badge keeping
the last change visible; the event is a `WorkQueueChange` variant, not a new watch kind; the poll
cadence is 60 s, matching the events feed's default. The cadence is anchored at the watch — the
acceptance pair pins one-interval-after-watch anchoring, so `watch_stack` carries the frame's now
(the inbox has no clock of its own).

**Deferred with consent:** none — no file crossed the 500-line budget (`group_ops.rs` grew to 651
production lines and was decomposed to 380 in this PR). The trunk watch's GitHub-only read
(`2026-11-21-trunk-watch-reads-github-com-only.md`) and the inbox's single-credential read
(`2026-11-22-github-inbox-reads-a-repository-with-one-projects-credential.md`) apply to stack rows
equally and stay recorded.
