# 2026-12-04 — `ListProjectAutomations` messages

**Type:** Feature · **PR:** #1099 (`#automations` 4/4)

`project.ProjectService` gains `ListProjectAutomations(ListProjectAutomationsRequest{
session_token, project_id})` answering `ListProjectAutomationsResponse{automations}`, one
`ProjectAutomation` per automation with its trigger and action summaries, run state, and pending
run. Generated TypeScript is regenerated in `tddy-client-web` and `tddy-rust-typescript-tests`.

Cross-package account: [docs/dev/changesets/2026-12-04-automations-web-list.md](../../../../docs/dev/changesets/2026-12-04-automations-web-list.md).
