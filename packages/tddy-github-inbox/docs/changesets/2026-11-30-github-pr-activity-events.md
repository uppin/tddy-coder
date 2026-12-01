# 2026-11-30 — GitHub PR events become activity events an orchestrator can watch

**Type:** Feature

The pull-request watch (`svc_pr_watch_wiring.rs`, beside the trunk watch) is a second consumer of
the inbox: one `subscribe(repo, [Pr, Checks, Comments])` per repository with a watched PR, whose
announcements drive `PrWatcher::on_pr_changed` — the snapshots built from the `pr`, `checks_at`
and `conversation` rows. A repository with no watched PR holds no subscription, so its feed
stops. Full record:
[`docs/dev/changesets/2026-11-30-github-pr-activity-events.md`](../../../../docs/dev/changesets/2026-11-30-github-pr-activity-events.md) (#1085).
