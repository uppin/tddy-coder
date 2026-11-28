# 2026-11-28 — Work item files: proto surface

**Type:** Feature

`types.proto`: `HostDocumentScope` gains `WORK_QUEUE_FILE` — a work item's file on the queue-owning
host, rooted at the owning session's `work-queue-files/` directory, addressed as
`<item_id>/<file_name>` (the two-segment shape the upload and staged scopes use).

`work_queue.proto`: `AttachWorkItemFile` and `DetachWorkItemFile` on `WorkQueueService` (each
answering `WorkItemLinksResponse`), `AttachWorkItemFileRequest` with a `WorkQueueFileSource` oneof —
a `session.StagedAttachmentRef` (the web's upload path), a path under the queue owner's own session's
artifacts, or a path inside the project's main repository (the agent tools' arms) — and
`DetachWorkItemFileRequest`. Both RPCs are served by the daemon that holds the queue, forwarded
there when the address names another host.

Cross-package: [the changeset entry](../../../docs/dev/changesets/2026-11-28-work-item-files.md).
