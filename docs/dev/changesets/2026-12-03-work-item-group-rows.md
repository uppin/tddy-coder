# 2026-12-03 — Work item group rows: one row over a group, expanded into its member PRs

**Type:** Feature
**Stack:** `#pr-groups` 2/5 of 5 — [PR #1108](https://github.com/uppin/tddy-coder/pull/1108) on n1 group-model (#1107), the stack root (`#1112`); n3 trunk-watch vaults (#1109, standalone), n4 stack follow (#1110), n5 group session (#1111)

The work-queue view folds each group item into **one collapsed row** carrying its roll-up — the
phase, `merged/total`, the checks summed over the members' heads, and one attention marker with the
count and, in its tooltip, each member and its reason — and expands it into its members: a
sub-header per stack (`stack #N`, or `stack` when unregistered) with its members bottom first, then
`free PRs`, each member a full `WorkItemRow` with its own status, checks and actions. The expansion
is the viewer's: remembered per queue in browser storage, collapsed by default, and the view renders
without a working store. A collapsed group costs no `QueryBranch` calls — its members' branches are
polled only while it is expanded.

Why: after n1 the queue carried groups but the view rendered every member as a top-level row and the
group as a row with no PR — noisier than before groups existed, and a multi-PR effort still unread in
one place.

Package entries: [`tddy-workqueue-web`](../../packages/tddy-workqueue-web/docs/changesets/2026-12-03-work-item-group-rows.md), [`tddy-storybook`](../../packages/tddy-storybook/docs/changesets/2026-12-03-work-item-group-rows.md).

Feature doc: [prstack-package.md](../../docs/ft/web/prstack-package.md) (the package's behaviour)
over [pr-stacking.md § Work item groups](../../docs/ft/coder/pr-stacking.md#work-item-groups) (the model).

**Decisions** (from the changeset): membership in the view is the group's own declaration — a node
leaves the top level only when its group is present and lists it, so a stale `member_of` (a group the
queue no longer holds, or a group that no longer lists the node) renders as a plain row and no item
ever disappears; a group's empty stack or empty free list renders no section; collapsed is the
default and a per-viewer convenience, so it lives in browser storage, not in the queue.

**Deferred with consent:** none — no file crossed the 500-line budget. The member-row polling stays
one `QueryBranch` per member per round while a group is expanded; batching is recorded under
[`2026-11-28-pr-stack-querybranch-call-volume-follow-ups.md`](../todo/2026-11-28-pr-stack-querybranch-call-volume-follow-ups.md),
not fixed here.
