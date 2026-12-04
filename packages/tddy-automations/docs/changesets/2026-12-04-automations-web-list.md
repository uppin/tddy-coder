# 2026-12-04 — A trigger and an action read as one line

**Type:** Feature · **PR:** #1099 (`#automations` 4/4)

`Trigger::summary()` and `Action::summary()` word a trigger and an action for the operator in one
line — `every 30 min` / `every 90 s` (whole hours, else whole minutes, else seconds), `cron <5
fields>`, `on <kinds or'd> of <session> + <delay>`; `send a turn to <session>`, `post a message to
<session>`, `stop <session>`, `resume <session>`. A session is named by its first eight
characters, as git names a commit. The daemon words it once, here, and the web reads the wording
instead of parsing a trigger.

Cross-package account: [docs/dev/changesets/2026-12-04-automations-web-list.md](../../../../docs/dev/changesets/2026-12-04-automations-web-list.md).
