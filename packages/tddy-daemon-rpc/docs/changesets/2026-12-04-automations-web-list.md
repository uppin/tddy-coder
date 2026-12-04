# 2026-12-04 — `ListProjectAutomations` serves the automations the web lists

**Type:** Feature · **PR:** #1099 (`#automations` 4/4)

`project.ProjectService` gains `ListProjectAutomations(session_token, project_id)`: the automations
of the project **on this host** that belong to the caller's OS user, each
`{automation_id, name, enabled, trigger_summary, action_summary, target_session_id,
created_by_session_id, next_run_at_unix_ms?, last_run?, pending?}` — `last_run` naming its outcome
`delivered` / `failed` / `skipped` / `coalesced` with the refusal or skip reason as the detail, and
`pending` naming the session the run waits for (the action's target). The handler reads the host's
`AutomationStore::list`; an unknown project answers empty, a host with no automations installed
answers `failed_precondition`. `ProjectHandler` carries the RPC, and the `unbundle_service_split`
residual-method lists register it.

Cross-package account: [docs/dev/changesets/2026-12-04-automations-web-list.md](../../../../docs/dev/changesets/2026-12-04-automations-web-list.md).
