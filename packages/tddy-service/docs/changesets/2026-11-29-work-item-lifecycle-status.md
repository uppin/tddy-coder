# 2026-11-29 — `SetWorkItemStatus` on the work-queue service

**Type:** Feature

`work_queue.proto` gains `SetWorkItemStatus(SetWorkItemStatusRequest) →
WorkItemLinksResponse`, beside the annotation calls it shares its shape with:
`session_token`, the queue `WorkQueueAddress`, `item_id`, the `kind`
(`done`/`on-hold`/`blocked`/`merged`/`closed`, or `derived` to clear an explicit
status) and the `note` (required for `blocked`). It answers the queue after the
change.

Cross-package: [the changeset entry](../../../docs/dev/changesets/2026-11-29-work-item-lifecycle-status.md).
