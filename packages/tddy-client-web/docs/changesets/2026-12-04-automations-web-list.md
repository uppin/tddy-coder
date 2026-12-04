# 2026-12-04 — The generated client carries `ListProjectAutomations`

**Type:** Feature · **PR:** #1099 (`#automations` 4/4)

`gen/project_pb.ts` regenerates for `ListProjectAutomations` and its messages
(`ProjectAutomation`, `AutomationLastRun`, `AutomationPendingRun`), and
`ProjectService.listProjectAutomations` answers through it.

Cross-package account: [docs/dev/changesets/2026-12-04-automations-web-list.md](../../../../docs/dev/changesets/2026-12-04-automations-web-list.md).
