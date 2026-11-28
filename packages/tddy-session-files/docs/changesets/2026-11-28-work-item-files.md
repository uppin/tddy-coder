# 2026-11-28 — Work item files: the WORK_QUEUE_FILE scope

**Type:** Feature

`host_documents` resolves the `WORK_QUEUE_FILE` scope — rooted at the owning session's
`work-queue-files/` directory, addressed as exactly `<item_id>/<file_name>`, the two-segment shape
`SESSION_UPLOAD` and `STAGED_ATTACHMENT` use, under the shared canonicalize-and-contain gate — so any
host reads a work item's file by reference, the way it reads a session artifact or a staged upload.

Cross-package: [the changeset entry](../../../docs/dev/changesets/2026-11-28-work-item-files.md).
