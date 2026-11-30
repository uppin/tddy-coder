# 2026-11-30 — GitHub PR events become activity events an orchestrator can watch

**Type:** Feature

The orchestrator prompt tells the agent its queue's pull requests are watched for it: their
changes arrive as its own `github_pr` activity (which never wakes it), and the details it needs
beyond that come from the work-queue PR tools, not from a poll. Full record:
[`docs/dev/changesets/2026-11-30-github-pr-activity-events.md`](../../../../docs/dev/changesets/2026-11-30-github-pr-activity-events.md) (#1085).
