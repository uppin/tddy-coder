# 2026-11-30 — GitHub PR events become activity events an orchestrator can watch

**Type:** Feature

`pr_activity` (new): `PrWatcher` — a session subscribes to a pull request, reads its snapshot
through the `PrSnapshotSource` port only when the GitHub inbox announces the PR changed, diffs it
with `pr_changes`, and publishes each change once per subscriber as its own
`SessionNotificationSource::GithubPr` activity; `pr_activity_text` words the one line. A PR's
first subscriber reads its baseline; the watch drops a PR one day after it merges or closes, and
stopped subscribers at every sweep; `sync_session` makes a queue owner's subscriptions match the
PRs its items carry. `WatchKind::GithubPr` (`github_pr`) joins `ALL` and matches the owner's own
records; the project log keeps `GithubPr` records though they are activity. See
[session-notifications.md § The pull-request watch](../session-notifications.md#the-pull-request-watch-pr_activity).
Full record: [`docs/dev/changesets/2026-11-30-github-pr-activity-events.md`](../../../../docs/dev/changesets/2026-11-30-github-pr-activity-events.md) (#1085).
