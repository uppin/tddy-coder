# 2027-01-02 — Readiness holds written as `limits.*` signals, set with a tool and an RPC

**Type:** Feature

`#queue-truth` 6/12 (`readiness-limits`). `QueueLimits` on the work queue; a pure evaluator in
`tddy-work-queue-rules` and a `ReadinessHoldsSync` refresher in `tddy-work-queue` that write each item's holds
as `limits.*` signals through the state door; `work_queue_set_limits` (tool) and `SetWorkQueueLimits` (RPC);
`holds` in the waves and status answers; a held-Start warning and limits popover in `tddy-workqueue-web`; and
the daemon's roster-fed `HoldFactsSource`, refreshed on lifecycle changes, roster updates and limit edits
(never a timer). Holds are read back from the stored signals, so the views need no host facts. Green did not
wait for the flat-deps row P383 (#1711): the new tool's name went in the list it left.

Packages: `tddy-work-queue` ([architecture](../../../packages/tddy-work-queue/docs/architecture.md)),
`tddy-changeset-format`, `tddy-tool-engine`, `tddy-daemon-rpc`, `tddy-tools`, `tddy-service-interface`,
`tddy-daemon`, `tddy-workqueue-web`. Product: [pr-stacking.md § Readiness
holds](../../ft/coder/pr-stacking.md#readiness-holds-added-2027-01-02-queue-truth-612).

Counting CI slots from running checks was deferred here and resolved by `#queue-truth` 7/12, see
[queue-truth-pr-state](2027-01-02-queue-truth-pr-state.md).
