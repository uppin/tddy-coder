# 2026-11-29 — `work_item_set_status` validates the explicit lifecycle kinds

**Type:** Feature

The `work_item_set_status` tool definition's `kind` argument becomes an `enum`
of the settable kinds plus `derived`, and its description states what each sets
and that a `blocked` status requires a reason. The tool body itself validates
through `tddy_work_queue::internal_status` (`parse_status_request` /
`set_item_status`), so the tool refuses before writing anything an unknown kind,
a derived-only kind, or a `blocked` without a note.

Cross-package: [the changeset entry](../../../docs/dev/changesets/2026-11-29-work-item-lifecycle-status.md).
