# 2026-11-28 — Work item files: the attachment icon and the file list on queue rows

**Type:** Feature

`parseWorkQueue` carries an item's `files` (`WorkItemFile { basename, sizeBytes }` — snake_case on
the wire, matching the Rust serde encoding). A row whose item carries files shows a paperclip and
the count (`work-item-attachments-<id>`, title naming the files); the expanded row lists each file
with its size (`work-item-files-<id>`, one line each). An item without files states nothing. No
separate listing RPC: the list rides `work_queue_json` in every snapshot the queue serves.

Cross-package: [the changeset entry](../../../../docs/dev/changesets/2026-11-28-work-item-files.md).
