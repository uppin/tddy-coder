# 2026-12-04 — The project handler lists a project's automations

**Type:** Feature · **PR:** #1099 (`#automations` 4/4)

`ProjectHandler` (the port) carries `list_project_automations`, and the service and test stubs
answer it; the daemon's handler implementation lives in `tddy-daemon-rpc`.

Cross-package account: [docs/dev/changesets/2026-12-04-automations-web-list.md](../../../../docs/dev/changesets/2026-12-04-automations-web-list.md).
