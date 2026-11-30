# Changeset: GitHub PR events become activity events an orchestrator can watch

**Date**: 2026-11-30
**Status**: 🔴 Red (contract + failing tests)
**Type**: Feature

## Affected Packages

`tddy-daemon-kernel`, `tddy-session-activity`, `tddy-session-lifecycle` (wiring, green),
`tddy-daemon-rpc` (wake, green), `tddy-telegram-control` (skip arm)

## Related Feature Documentation

- [docs/ft/daemon/project-concept.md](../../ft/daemon/project-concept.md) — § Watching the trunk / Watching sessions
- `packages/tddy-github-inbox/docs/architecture.md` — the feed this rides on
- Work item n21 (queue `01a20f10-4a30-7df1-8c63-d12aec760d68`)

## Summary

Today an orchestrator learns a PR merged, got pushed, went red or was reviewed only by asking
GitHub (`gh pr view`, `scripts/ci-status.sh`) — every agent spending the operator's shared 5,000
REST requests/hour. The daemon already reads each repository's events feed once, centrally, in
`GithubInbox` (conditional, `304`s free, pending checks re-read every 30 s). This change turns what
that feed announces into **activities of the subscribing session**, of a new session-own source
`GithubPr`, watched with a self-watch of kind **`github_pr`** — exactly as the trunk watch
(`#orchestra` 5/9) does for trunk commits.

**No new polling.** `PrWatcher` holds no loop and no clock. It reads a PR only when the inbox
announces that PR's row changed, and only while a live session subscribes to it; the read is the
inbox's ETag-revalidated cache.

## Design

- **Subscription** `PrSubscription { session_id, os_user, project_id, repo, number }`. The daemon
  subscribes a work queue's **owner** to every PR assigned to one of its items
  (`work_item_assign_pr`), and unsubscribes on `work_item_unassign_pr`, on item close, and when the
  session stops. The first subscriber reads the **baseline** (announces nothing); later ones share it.
- **Snapshot** `PrSnapshot` — state (open/closed/merged), draft, head SHA, merge SHA, settled checks
  (`Pending` / `Passed` / `Failed{failing}`), reviews, comment count — built by the inbox adapter from
  the `Pr`, `ChecksAt{head}` and `Conversation` rows.
- **Diff** `pr_changes(before, after) -> Vec<PrChange>`: `Merged{sha}`, `Closed`, `Reopened`,
  `ReadyForReview`, `ConvertedToDraft`, `HeadPushed{from,to}`, `ChecksPassed`, `ChecksFailed{failing}`
  (once per head, on settling), `Reviewed{author,state}` per new review, `Commented{count}`.
- **Publish**: one `SessionNotification` per change per subscriber, `source: GithubPr`,
  `kind: Activity`, `text` one line e.g. `acme/app#42 (Add login): checks failed: lint, test`.
  Session-own (`is_a_sessions_own`): the drawer, Telegram and desktop skip it; the project log keeps
  it; the idle waker wakes on it (like `TrunkCommit`).
- **Wiring (green)**: in `tddy-session-lifecycle`'s trunk-watch wiring task, keep one
  `GithubInbox::subscribe(repo, [Pr, Checks, Comments])` per repo in `PrWatcher::watched_repos()`,
  map each `InboxEvent` row (`Pr{n}`, `PrForHead`, `ChecksAt{sha}` → PR by cached head,
  `Conversation{n}`) to `on_pr_changed(repo, n, now)`. The inbox's own step already runs in that task.

## Scope

- [x] Contract: `tddy_session_activity::pr_activity` (types, `PrSnapshotSource`, `PrWatcher`) — `todo!` bodies
- [x] `SessionNotificationSource::GithubPr`, `WatchKind::GithubPr` (`github_pr`), DTO/proto/telegram arms
- [x] Failing tests
- [ ] Green: `pr_changes`, `pr_activity_text`, `PrWatcher`
- [ ] Green: `WatchKind::ALL`/`of`, own-activity match, `is_a_sessions_own`, log `wants`, `watch_wake`
- [ ] Green: inbox `PrSnapshotSource` adapter + wiring (assign/unassign/close/stop hooks)
- [ ] Green: orchestrator prompt / watch-tool docs name `github_pr`

## Acceptance Tests

`packages/tddy-session-activity/tests/pr_activity_acceptance.rs` (18, all red):
diff — baseline silent, unchanged silent, merge, close/reopen, draft/ready, push, checks settle
once, back-to-pending silent, reviews + comments, one-line text; watcher — merge reaches every
subscriber, shared baseline read, unsubscribed PR never read, stopped subscriber dropped, unsubscribe,
no-op announcement, watched repos; source is session-own.

`src/session_watches/matcher.rs` `github_pr_tests` (3 red + 1 guard): kind parses, record maps to
kind, self-watch matches own PR activity; another session's watch does not.

## Prerequisites / cross-check

- [2026-11-22-github-inbox-reads-a-repository-with-one-projects-credential.md](../todo/2026-11-22-github-inbox-reads-a-repository-with-one-projects-credential.md) — ⚠ constrains: PR rows are read with the most recent subscribing project's credential; acceptable here (same as trunk).
- [2026-11-21-trunk-watch-reads-github-com-only.md](../todo/2026-11-21-trunk-watch-reads-github-com-only.md) — ⚠ same github.com-only limit.
- `packages/tddy-session-activity/docs/code-issues/complexity-service-stream-acp-replay.md` — unrelated.

## Open questions

1. Subscribe only work-item-assigned PRs, or also let an agent subscribe any PR explicitly (a
   `watch_pr` tool)? Planned: assigned PRs only.
2. Should `ChecksFailed`/`Merged`/`ChangesRequested` be `AttentionRequired` (wake) and the rest
   `Activity`? Planned: all `Activity` + waker wakes on source, like trunk commits.
3. A daemon restart loses baselines (inbox is in-memory): the first announcement after restart is
   a baseline, so a change during downtime is missed. Accept, or persist last snapshots?
