# 2026-11-28 — Work item files: the model field and the durable store

**Type:** Feature

`WorkItem` gains `files: Vec<WorkItemFile>` (`{ basename, size_bytes }`, serde default, skipped when
empty — an old reader of `work-queue.yaml` sees nothing new), so the list is queue data: it rides
`work_queue_json` and every `WatchWorkQueue` revision, and the web needs no listing RPC.

`session_work_queue_files` holds the bytes durably on the queue's owner host, under the owning
session's directory — `<sessions>/<session_id>/work-queue-files/<item_id>/<basename>` — so they live
and are removed with the session, exactly as `work-queue.yaml` is. The staged-attachment root is
deliberately not the store (it is restart-cleared); the staged path is reused only as the upload
mechanism. Every path segment is validated as a pure basename before it is joined, directories are
created by the store alone, and each file is written exclusively (`create_new`): an existing file is
a refusal, never a truncation. Reading the bytes back runs the full host-document containment gate.

Cross-package: [the changeset entry](../../../docs/dev/changesets/2026-11-28-work-item-files.md).
