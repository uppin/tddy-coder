# 2026-11-30 — GitHub PR events become activity events an orchestrator can watch

**Type:** Feature

`SessionNotificationSource::GithubPr` (new): a pull request a session subscribes to changed on
GitHub. It is session-own (`is_a_sessions_own`), so the operator surfaces skip it and the project
log keeps it for the subscriber's self-watch. Full record:
[`docs/dev/changesets/2026-11-30-github-pr-activity-events.md`](../../../../docs/dev/changesets/2026-11-30-github-pr-activity-events.md) (#1085).
