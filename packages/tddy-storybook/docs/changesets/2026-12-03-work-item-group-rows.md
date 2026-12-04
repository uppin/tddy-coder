# 2026-12-03 — Work item group row stories

**Type:** Feature
**PR:** [#1108](https://github.com/uppin/tddy-coder/pull/1108) (`#pr-groups` 2/5)

`WorkQueue/WorkItemGroupRow` — the eight states of a work item group's row (`#pr-groups` 2/5),
rendering the real `WorkItemGroupRow` from `tddy-workqueue-web` over fixture sections and roll-ups,
with the member rows as placeholders (in the queue view each is a full `WorkItemRow`):

`Collapsed`, `ExpandedOneStack`, `TwoStacksAndFreePrs`, `MixedWithAttention`, `AllMerged`, `Empty`,
`FailingChecks`, `RollupNotYetRead` — the last before the status stream has answered for the group.

The stories were written and reviewed before the component was implemented (Storybook-first).
