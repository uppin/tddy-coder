# 2026-11-30 — The project-home prompt names the session attach sources

**Type:** Feature

The orchestrator/home prompt's `work_item_attach_file` line now names where a file may come from:
the session's own artifacts or uploads, another session of the queue's project (via
`source_session_id`), or the project's repository.

Full record: [`docs/dev/changesets/2026-11-30-work-item-attach-session-files.md`](../../../../docs/dev/changesets/2026-11-30-work-item-attach-session-files.md).
