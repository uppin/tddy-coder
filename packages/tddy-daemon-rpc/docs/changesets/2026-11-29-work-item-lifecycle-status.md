# 2026-11-29 — `SetWorkItemStatus` and the status-writing tool

**Type:** Feature

Two write paths for a work item's explicit lifecycle status, both served by the
same `tddy_work_queue::internal_status` rules:

- The exec tool `work_item_set_status` validates through
  `parse_status_request`/`set_item_status` and shares the queue-edit helper the
  RPC uses.
- The RPC `SetWorkItemStatus(item_id, kind, note)`
  (`work_queue/annotations.rs`), wired like the annotation calls: the same
  access check, the same peer forwarding, the same queue answer, `not_found`
  for an unknown item and `invalid_argument` for a refused request. The handler
  trait's default stays `unimplemented`, so a host that does not serve it
  refuses with the trait's own status.

The tool's acceptance suite gains five `work_item_set_status` tests, and
`work_item_lifecycle_status_rpc_acceptance.rs` covers the RPC end to end.

Cross-package: [the changeset entry](../../../docs/dev/changesets/2026-11-29-work-item-lifecycle-status.md).
