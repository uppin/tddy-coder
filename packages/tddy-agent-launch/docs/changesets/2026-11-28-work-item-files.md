# 2026-11-28 — Work item files: the start-path delivery

**Type:** Feature

Wherever a start request names a work-queue parent and a `work_item_id`, the item's files are
appended to its attachments before anything materializes — as `HostDocumentRef`s under the
`WORK_QUEUE_FILE` scope naming the queue owner's host and session, listed through this daemon's
queue handler (which answers an address it holds and forwards one a peer holds). Applied at every
materialization seam — `svc_start_session_core`, `tool_session_spawn` and the CLI harness prelude —
so a child of an item carries the item's files however it was started. A start naming neither
returns untouched, so a host without the work-queue RPC families serves every ordinary start; only a
start that names an item — which such a host could not serve anyway — is refused with the families'
`FAILED_PRECONDITION`. The orchestrator's project-home prompt names the three tools.

Cross-package: [the changeset entry](../../../docs/dev/changesets/2026-11-28-work-item-files.md).
