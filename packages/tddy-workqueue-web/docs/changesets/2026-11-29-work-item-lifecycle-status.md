# 2026-11-29 — Rows set and show explicit lifecycle statuses

**Type:** Feature

A row states and sets its explicit lifecycle status: a `done` item wears a green
✓ (`work-item-done-mark-<id>`), `on-hold` reads as an "on hold" chip and
`blocked` as a "blocked" chip with the reason as tooltip — in #1074's compact
chip style (`data-chip="status"`) — and `done`/`merged`/`closed` rows are
dimmed, marked `data-finished` and fold away behind the list's **Hide finished**
checkbox (`work-queue-hide-finished`).

Each row's header carries a status menu (`WorkItemStatusControl`,
`work-item-status-select-<id>`) reachable without expanding the row: choosing a
settable kind applies it at once, `blocked` reveals a reason input
(`work-item-status-note-<id>`) and an Apply button
(`work-item-status-apply-<id>`, disabled while the note is blank), and
`derived` clears an explicit status. `WorkItemList` takes the `onSetStatus`
prop; `WorkQueueView` wires it to the RPC through `useWorkQueueMutations` —
which also carries the view's other row mutations (repoint, reorder, pull) and
shows a refused status on the row it acted on.

Cross-package: [the changeset entry](../../../docs/dev/changesets/2026-11-29-work-item-lifecycle-status.md).
