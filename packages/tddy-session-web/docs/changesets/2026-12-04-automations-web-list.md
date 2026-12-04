# 2026-12-04 — `useAutomations` polls the Work queue pane's automations

**Type:** Feature · **PR:** #1099 (`#automations` 4/4)

`useAutomations(client, sessionToken, projectId)` polls `ProjectService.ListProjectAutomations`
every five seconds — the pending waits' cadence — and answers the project's automations mapped to
`AutomationView` (`null` where the proto leaves a run state absent) with a failed poll's text in
`error`, keeping the last listing. `SessionWorkQueueTab` mounts `AutomationsSection` with it under
the pending-waits indicator, on the same host client the indicator reads.

Cross-package account: [docs/dev/changesets/2026-12-04-automations-web-list.md](../../../../docs/dev/changesets/2026-12-04-automations-web-list.md).
