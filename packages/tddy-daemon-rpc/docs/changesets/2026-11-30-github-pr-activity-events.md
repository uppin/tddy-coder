# 2026-11-30 — GitHub PR events become activity events an orchestrator can watch

**Type:** Feature

Both assignment paths (`work_item_assign_pr` and `unassign` as the work tools and the
`WorkItemLinks` RPC, and an item's removal) now sync the queue owner's PR subscriptions after a
successful edit (`exec_tool/work_queue_tools/pr_watch_sync.rs`): the PRs still assigned
subscribed, the ones no longer assigned unsubscribed. A `github_pr` self-watch is accepted like a
`trunk_commit` one; the waker takes no PR event. Full record:
[`docs/dev/changesets/2026-11-30-github-pr-activity-events.md`](../../../../docs/dev/changesets/2026-11-30-github-pr-activity-events.md) (#1085).
