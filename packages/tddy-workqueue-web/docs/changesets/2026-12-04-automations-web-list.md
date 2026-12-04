# 2026-12-04 — `AutomationsSection`, the read-only automations list

**Type:** Feature · **PR:** #1099 (`#automations` 4/4)

`AutomationsSection` (exported from `tddy-workqueue-web` with `AutomationView`,
`AutomationLastRunView`, `AutomationsSectionProps`) lists a project's automations read-only: one
row per automation with its name, trigger and action as the daemon words them, whether it is
enabled (a disabled one dimmed, marked "disabled"), when it runs next and what its last run did —
relative ("in 4 min", "12 min ago") with the absolute time as a tooltip — and a pending run as
"pending — waiting for <session> to become idle", the session named by its first eight
characters. An empty project shows "No automations"; a failed listing shows its error. Editing
stays with the orchestrator tools.

Cross-package account: [docs/dev/changesets/2026-12-04-automations-web-list.md](../../../../docs/dev/changesets/2026-12-04-automations-web-list.md).
