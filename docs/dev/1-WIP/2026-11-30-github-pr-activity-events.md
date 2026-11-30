# Changeset: GitHub PR events become activity events an orchestrator can watch

**Date**: 2026-11-30
**Status**: 🟢 Green (implemented; CI pending)
**Type**: Feature

## Affected Packages

`tddy-daemon-kernel`, `tddy-session-activity`, `tddy-session-lifecycle` (wiring, green),
`tddy-daemon-rpc` (wake, green), `tddy-telegram-control` (skip arm)

## Related Feature Documentation

- [docs/ft/daemon/project-concept.md](../../ft/daemon/project-concept.md) — § Watching the trunk / Watching sessions
- `packages/tddy-github-inbox/docs/architecture.md` — the feed this rides on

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
  session stops. A PR stays watched **after** it merges or closes — its subscriber still hears of a
  reopen or a late review — and leaves the watch only once it has been merged or closed for **more
  than one day**, which the watcher drops on its next step. The first subscriber reads the
  **baseline** (announces nothing); later ones share it.
- **Restart** (`Daemon restart`, operator decision): nothing automatic, and no events are replayed.
  The watcher holds no persisted baselines — after a daemon restart the first observation of every
  subscribed PR is a fresh baseline that announces nothing, so a change made while the daemon was
  down is simply never announced. Accepted.
- **Snapshot** `PrSnapshot` — state (open/closed/merged), draft, head SHA, merge SHA, settled checks
  (`Pending` / `Passed` / `Failed{failing}`), reviews, comment count — built by the inbox adapter from
  the `Pr`, `ChecksAt{head}` and `Conversation` rows.
- **Diff** `pr_changes(before, after) -> Vec<PrChange>`: `Merged{sha}`, `Closed`, `Reopened`,
  `ReadyForReview`, `ConvertedToDraft`, `HeadPushed{from,to}`, `ChecksPassed`, `ChecksFailed{failing}`
  (once per head, on settling), `Reviewed{author,state}` per new review, `Commented{count}`.
- **Publish**: one `SessionNotification` per change per subscriber, `source: GithubPr`,
  `kind: Activity`, `text` one line e.g. `acme/app#42 (Add login): checks failed: lint, test`.
  Session-own (`is_a_sessions_own`): the drawer, Telegram and desktop skip it; the project log keeps
  it. **PR events never wake anyone**: they are never `AttentionRequired`, and the waker
  (`watch_wake`) does not take them as cues — a PR event is returned by a watch's wait or monitor,
  never typed into an idle orchestrator's conversation.
- **Wiring (green)**: in `tddy-session-lifecycle`'s trunk-watch wiring task, keep one
  `GithubInbox::subscribe(repo, [Pr, Checks, Comments])` per repo in `PrWatcher::watched_repos()`,
  map each `InboxEvent` row (`Pr{n}`, `PrForHead`, `ChecksAt{sha}` → PR by cached head,
  `Conversation{n}`) to `on_pr_changed(repo, n, now)`. The inbox's own step already runs in that task.

## Scope

- [x] Contract: `tddy_session_activity::pr_activity` (types, `PrSnapshotSource`, `PrWatcher`) — `todo!` bodies
- [x] `SessionNotificationSource::GithubPr`, `WatchKind::GithubPr` (`github_pr`), DTO/proto/telegram arms
- [x] Failing tests
- [x] Green: `pr_changes`, `pr_activity_text`, `PrWatcher` (with the one-day drop of a merged or
      closed PR)
- [x] Green: `WatchKind::ALL`/`of`, own-activity match, `is_a_sessions_own`, log `wants`
- [x] Green: `watch_wake` guard — a PR event is no wake cue
- [x] Green: inbox `PrSnapshotSource` adapter + wiring (assign/unassign/close/stop hooks)
- [x] Green: orchestrator prompt / watch-tool docs name `github_pr`

## Green notes

- `PrDetail` gained `merge_commit_sha: Option<String>` — the merge commit a merged announcement
  names; parsed from the PR's own JSON field.
- `PrWatcher` also answers `watched_prs(repo)` (what the wiring maps a checks announcement
  against), `subscriptions_of(session_id)` and `sweep(now)` (stopped subscribers and PRs settled
  for more than a day out), and takes `sync_session(...)` — the one hook the assignment paths
  call after an edit, which makes a queue owner's subscriptions match its items' PRs.
- The wiring lives beside the trunk watch: `svc_pr_watch_wiring.rs` (adapter, event mapping, the
  per-repository inbox subscription) driven from the same task `spawn_trunk_watch` runs, and the
  assignment hooks call `sync_session` from both assignment paths (the work tool and the
  `WorkItemLinks` RPC). The hook glue itself is a direct call into the tested `sync_session`; its
  end-to-end behaviour is covered by CI's daemon acceptance suites.

## Validation

- Scoped local: `tddy-session-activity` fully green (25 PR-acceptance + 114 lib unit tests, all
  suites of the package); `cargo check --tests` clean for every touched crate; `cargo fmt` clean.
  A whole-package `./test` over the touched set was aborted by disk exhaustion on this host
  (`/mnt/data` hit 100% mid-build); per the operating rules the remaining packages are verified by
  CI, not locally.
- File-length gate: `pr_activity.rs` reached 540 production lines (new file) — its split is
  **deferred to a follow-up branch after this stack lands**, because the stacked dependent PR also
  touches this file and a split here would turn every later node into a conflict.
  `work_queue_tools.rs` (464 → 547) was decomposed in this PR: the queue-edit sync hook moved to
  `exec_tool/work_queue_tools/pr_watch_sync.rs` (464 again).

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

## Decisions (operator, 2026-11-30 — override the planned answers below)

1. **Watched PRs**: every PR on the work queue — assigned to a work item. A PR is excluded only
   once it has been merged or closed for **more than one day**; a PR closed less than a day ago is
   still watched. There is **no** explicit `watch_pr` tool: subscription follows assignment only.
2. **Waking**: PR events **never** wake anyone automatically. They are activity events a watch can
   match and a wait can return — never `AttentionRequired`, never a `wake_when_idle` cue
   (`watch_wake` takes no `GithubPr` notification).
3. **Restart**: nothing automatic, and no events are replayed. After a daemon restart the first
   observation is a fresh baseline and emits nothing; no baselines are persisted.

## Planned (superseded by the decisions above; kept for the record)

1. Subscribe only work-item-assigned PRs, or also let an agent subscribe any PR explicitly (a
   `watch_pr` tool)? Planned: assigned PRs only. — **As decided (1).**
2. Should `ChecksFailed`/`Merged`/`ChangesRequested` be `AttentionRequired` (wake) and the rest
   `Activity`? Planned: all `Activity` + waker wakes on source, like trunk commits. — **Overruled
   (2): all `Activity`, and the waker takes no PR event.**
3. A daemon restart loses baselines (inbox is in-memory): the first announcement after restart is
   a baseline, so a change during downtime is missed. Accept, or persist last snapshots? Planned:
   accept. — **As decided (3).**
