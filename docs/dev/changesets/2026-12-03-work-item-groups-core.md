# 2026-12-03 — Work item groups: the group model, its roll-up status and the `work_group_*` tools

**Type:** Feature
**Stack:** `#pr-groups` 1/5 of 5 — [PR #1107](https://github.com/uppin/tddy-coder/pull/1107), the stack root (`#1112`); n2 group rows (#1108), n3 trunk-watch vaults (#1109, standalone), n4 stack follow (#1110), n5 group session (#1111)

A work item can be a **group**: one item over one or more GitHub stacks plus any number of free
(unstacked) PRs. Each member PR is an ordinary work item that records `member_of`; the group item
carries `group: WorkItemGroup { stacks, free }`, each stack bottom first with GitHub's registered
stack number when it has one. The group's status **rolls up** from its members — derived on every
read, never stored — and the status stream, `work_queue_status` and the new `work_group_status` all
carry it. Five owner tools create a group, add, remove and move its members, and read the roll-up
beside every member's own status.

Why: a work item references at most one PR, so a multi-PR effort queued as one item (`#automations`
was item n33 over #1096–#1099) showed no PR and no checks — `work_queue_status` reads one head per
item. Tracked as a group, its CI, merged count and trouble read in one place, with every member
still an ordinary item the existing engines act on.

Package entries: [`tddy-changeset`](../../packages/tddy-changeset/docs/changesets/2026-12-03-work-item-groups.md), [`tddy-work-queue`](../../packages/tddy-work-queue/docs/changesets/2026-12-03-work-item-groups.md), [`tddy-github`](../../packages/tddy-github/docs/changesets/2026-12-03-work-item-groups.md), [`tddy-service`](../../packages/tddy-service/docs/changesets/2026-12-03-work-item-groups.md), [`tddy-tool-engine`](../../packages/tddy-tool-engine/docs/changesets/2026-12-03-work-item-groups.md), [`tddy-daemon-rpc`](../../packages/tddy-daemon-rpc/docs/changesets/2026-12-03-work-item-groups.md), [`tddy-agent-launch`](../../packages/tddy-agent-launch/docs/changesets/2026-12-03-work-item-groups.md), [`tddy-tools`](../../packages/tddy-tools/docs/changesets/2026-12-03-work-item-groups.md), [`tddy-session-lifecycle`](../../packages/tddy-session-lifecycle/docs/changesets/2026-12-03-work-item-groups.md).

Feature doc: [pr-stacking.md § Work item groups](../../docs/ft/coder/pr-stacking.md#work-item-groups).

**Decisions** (from the changeset): members are nested items, because every per-PR action and
status already keys on item id; the members are the units for needs, waves, schedules and landing,
and a group has none of its own — naming a group as a need is refused rather than expanded; a
propagation armed on a group is refused (the group session, 5/5, fans a cascade deliberately); the
stack is read once at add time (following it is 4/5); the roll-up is derived, never stored, so it
cannot go stale and needs no migration.

**Deferred with consent:** two files the PR pushed past the 500-production-line budget
(`tddy-changeset`'s `changeset/work_queue.rs` 497 → 538, `tddy-daemon-rpc`'s
`exec_tool/work_queue_tools.rs` 489 → 527) — split after the stack lands,
`docs/dev/todo/2026-12-03-pr-groups-group-model-deferred-oversized-file-splits.md`.
