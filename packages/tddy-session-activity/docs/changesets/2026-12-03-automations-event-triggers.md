# 2026-12-03 — The project log's records name their watch kind before they are records

**Type:** Feature · **PR:** #1098 (`#automations` 3/4)

`ProjectNotificationLog::records(notification)` answers whether the log keeps a notification as a
record, so a consumer of the log's records — the automations engine's event feed — can ask the same
question the subscriber does; `WatchKind::of_notification` answers the kind a record would carry
from the notification itself, beside `WatchKind::of` on the stored record. Both share one matching
body, so the watch vocabulary and the log's own record rule cannot drift.

Cross-package account: [docs/dev/changesets/2026-12-03-automations-event-triggers.md](../../../../docs/dev/changesets/2026-12-03-automations-event-triggers.md).
