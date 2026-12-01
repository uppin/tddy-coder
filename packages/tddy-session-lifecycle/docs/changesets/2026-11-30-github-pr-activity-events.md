# 2026-11-30 — GitHub PR events become activity events an orchestrator can watch

**Type:** Feature

`svc_pr_watch_wiring.rs` (new), beside the trunk watch: the host's `GithubInbox` rows become a
PR's `PrSnapshot` (`pr_snapshot_from_rows`), one inbox subscription is kept per watched
repository, every announcement is mapped to the watched PR it concerns (a `ChecksAt` row by the
head last seen, a `PrForHead` row from the cache, never a request), and the same task that drives
the trunk watcher steps the PR watch and sweeps it. `DaemonSessionHost::pr_watcher` hands the
watcher to the assignment hooks. Full record:
[`docs/dev/changesets/2026-11-30-github-pr-activity-events.md`](../../../../docs/dev/changesets/2026-11-30-github-pr-activity-events.md) (#1085).
