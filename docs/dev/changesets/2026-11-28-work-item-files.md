# 2026-11-28 — Work item files: attachments a work-queue item carries into its spawned sessions

**Type:** Feature

A work item carries files (`WorkItem.files`, queue data riding `work_queue_json` and every
`WatchWorkQueue` revision). The bytes live durably on the queue's owner host under the owning
session's directory (`work-queue-files/<item_id>/<basename>`); a new `HostDocumentScope::WorkQueueFile`
lets any host read them by reference. `AttachWorkItemFile` / `DetachWorkItemFile` are served by the
owner host and forwarded like every addressed call; the agent tools are
`work_item_attach_file` / `work_item_detach_file` / `work_item_list_files`. Spawn delivery is
injected below every start surface, so a child of an item carries the item's files however it was
started. Deleting an item removes its files.

Per-package entries: [tddy-service](../../packages/tddy-service/docs/changesets/2026-11-28-work-item-files.md),
[tddy-changeset](../../packages/tddy-changeset/docs/changesets/2026-11-28-work-item-files.md),
[tddy-work-queue](../../packages/tddy-work-queue/docs/changesets/2026-11-28-work-item-files.md),
[tddy-daemon-rpc](../../packages/tddy-daemon-rpc/docs/changesets/2026-11-28-work-item-files.md),
[tddy-tool-engine](../../packages/tddy-tool-engine/docs/changesets/2026-11-28-work-item-files.md),
[tddy-session-files](../../packages/tddy-session-files/docs/changesets/2026-11-28-work-item-files.md),
[tddy-agent-launch](../../packages/tddy-agent-launch/docs/changesets/2026-11-28-work-item-files.md),
[tddy-workqueue-web](../../packages/tddy-workqueue-web/docs/changesets/2026-11-28-work-item-files.md).

Feature: [work-item-files.md](../../docs/ft/coder/work-item-files.md) — PR #1067.
