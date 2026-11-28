# 2026-11-28 — Work item files: attachments a work-queue item carries into its spawned sessions

A work item can carry files: the queue row shows an attachment count for an item that has them and
lists them, name and size, in the expanded row; `work_item_attach_file` / `work_item_detach_file` /
`work_item_list_files` manage them under the queue's access rules; and every session started for
the item — the agent's `work_item_spawn_session`, a `StartSession` naming `work_item_id`, or the
web "Start session" — receives them as start attachments, materialized into its
`artifacts/attachments/` before the agent's first turn, with a failed attachment failing the start
as for any other attachment.

Feature: [work-item-files.md](../work-item-files.md)
