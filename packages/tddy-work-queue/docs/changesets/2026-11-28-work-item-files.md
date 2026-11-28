# 2026-11-28 — Work item files: the model ops and the trait surface

**Type:** Feature

`item_ops/item_files.rs` carries the pure list ops — `record_attached_file` (a duplicate basename
refused, at most `MAX_FILES_PER_ITEM` = 20 per item, refusals naming the limit), `record_detached_file`,
`files_of` — beside `item_annotations`, the pattern its limits and refusals follow. The
`WorkQueueHandler` trait gains `attach_work_item_file` and `detach_work_item_file` with default
`unimplemented` bodies, and the generated `WorkQueueServiceImpl` delegates them to the handler — so a
host that implements neither refuses with the trait's own status rather than being forced to.

Cross-package: [the changeset entry](../../../docs/dev/changesets/2026-11-28-work-item-files.md).
