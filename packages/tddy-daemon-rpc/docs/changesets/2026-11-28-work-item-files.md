# 2026-11-28 — Work item files: the daemon serving, the tools and the delete cleanup

**Type:** Feature

`work_queue/item_files.rs` serves `AttachWorkItemFile` and `DetachWorkItemFile`: forward-first like
every addressed call, then the attach resolves its source bytes through the host-document gates
(local read, or a peer's staged fetch streamed and held to this host's `max_attachment_bytes` on
every arm), writes the store exclusively, records the entry — rolling the bytes back when the record
is refused — and consumes the staged upload it promoted (deleted where this host can reach it; a
peer's copy stays in the staging root's own restart-cleared lifecycle). A detach removes the bytes
first, then the entry, so a refusal leaves the queue exactly as it was.

The three agent tools — `work_item_attach_file`, `work_item_detach_file`, `work_item_list_files` —
are served on their own arm of the stack-tool dispatcher (the attach resolves a session-artifact or
repo-file source; no agent stages bytes), offered to the owner, the list also to an addressed
session. Deleting a work item removes its files directory alongside the queue mutation.

Cross-package: [the changeset entry](../../../docs/dev/changesets/2026-11-28-work-item-files.md).
