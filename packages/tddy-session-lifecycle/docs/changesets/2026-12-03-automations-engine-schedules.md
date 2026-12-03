# 2026-12-03 — Orchestrators schedule turns and messages with cron and interval automations

**Type:** Feature · **PR:** #1097 (`#automations` 2/4)

`DaemonSessionHost::with_automations_opened` (`svc_automations_wiring.rs`): the store a host keeps
its automations in, opened by the composition root beside the notification log and the watches.
