# 2026-11-30 — GitHub PR events become activity events an orchestrator can watch

**Type:** Feature

Pull-request changes on GitHub (merged, closed, reopened, ready or back to draft, pushed, checks
passed or failed, reviewed, commented) became **activities of the subscribing session**, from the
new session-own source `SessionNotificationSource::GithubPr`, watched as `WatchKind::GithubPr` —
the same shape as the trunk watch. An orchestrator hears its PRs through its own activity log and
watches instead of every agent polling GitHub.

**No new polling.** `tddy_session_activity::pr_activity::PrWatcher` holds no loop and no clock. It
reacts only to the change announcements `GithubInbox` already makes from its conditional events
feed, and reads a PR only while a live session subscribes to it; the read is the inbox's
ETag-revalidated cache.

## Decisions (operator, 2026-11-30)

1. **Watched PRs**: every PR assigned to a work item of a work queue. A PR is excluded only once
   it has been merged or closed for more than one day; a PR closed less than a day ago is still
   watched. There is no explicit `watch_pr` tool — subscription follows assignment only.
2. **Waking**: PR events never wake anyone automatically. They are activity events a watch can
   match and a wait can return — never `AttentionRequired`, never a `wake_when_idle` cue.
3. **Restart**: nothing automatic, and no events are replayed. After a daemon restart the first
   observation of every PR is a fresh baseline that announces nothing; no baselines are persisted.

## Design

- **Subscription** `PrSubscription { session_id, os_user, project_id, repo, number }`. The daemon
  subscribes a work queue's owner to every PR assigned to one of its items — from both assignment
  paths, the `work_item_assign_pr` tool and the `WorkItemLinks` RPC — and unsubscribes when the PR
  is unassigned, the item is removed, or the session stops (the watcher's liveness sweep). A PR's
  first subscriber reads its **baseline** (announces nothing); later ones share it.
- **Snapshot** `PrSnapshot` — state (open/closed/merged), draft, head SHA, merge SHA, settled
  checks (`Pending` / `Passed` / `Failed{failing}`), reviews, comment count — built by the inbox
  adapter from the `pr`, `checks_at` and `conversation` rows. `PrDetail` gained
  `merge_commit_sha`, so a merged announcement can name the merge commit.
- **Diff** `pr_changes(before, after) -> Vec<PrChange>`: `Merged{sha}`, `Closed`, `Reopened`,
  `ReadyForReview`, `ConvertedToDraft`, `HeadPushed{from,to}`, `ChecksPassed`, `ChecksFailed{failing}`
  (once per head, on settling), `Reviewed{author,state}` per new review, `Commented{count}`.
- **Publish**: one `SessionNotification` per change per subscriber, `source: GithubPr`,
  `kind: Activity`, `text` one line, e.g. `acme/app#42 (Add login): checks failed: lint, test`.
  Session-own (`is_a_sessions_own`): the drawer, Telegram and the desktop skip it; the project log
  keeps it for the subscriber's self-watch; the waker takes no PR event.
- **Wiring** (`svc_pr_watch_wiring.rs`, driven by the trunk-watch task): one
  `GithubInbox::subscribe(repo, [Pr, Checks, Comments])` per repository in `PrWatcher::watched_repos()`,
  each announcement mapped to the watched PR it concerns (`Pr{n}`, `Conversation{n}` directly;
  `ChecksAt{sha}` by the head last seen; `PrForHead` from the inbox's cache, never a request), and
  a sweep that drops stopped subscribers and PRs settled for more than a day.

## Acceptance tests

- `packages/tddy-session-activity/tests/pr_activity_acceptance.rs` (25): diff — baseline silent,
  unchanged silent, merge, close/reopen, draft/ready, push, checks settle once, back-to-pending
  silent, reviews + comments, one-line text; watcher — merge reaches every subscriber, shared
  baseline read, unsubscribed PR never read, stopped subscriber dropped, unsubscribe, no-op
  announcement, watched repos, the one-day exclusion (still watched under a day, dropped after,
  a reopen unsets the settlement), the restart baseline, the assignment sync, the wake guard;
  source is session-own.
- `src/session_watches/matcher.rs` `github_pr_tests` (4): kind parses, record maps to kind,
  self-watch matches own PR activity; another session's watch does not.
- `watch_wake.rs`: a PR event is never a wake cue.
- `project_home_session_watch_acceptance.rs`: an orchestrator may self-watch `github_pr` alone,
  as with `trunk_commit`; any other kind of self-watch is still refused.

## Validation

- Scoped local: `tddy-session-activity` fully green (25 acceptance + 114 lib unit tests);
  `cargo check --tests` clean for every touched crate; `cargo fmt` clean. A whole-package
  `./test` over the touched set was aborted by disk exhaustion on the host mid-build; the
  remaining packages are verified by CI.
- File-length gate: `pr_activity.rs` reached 540 production lines (new file) — its split is
  deferred to a follow-up branch after this stack lands, because the stacked dependent PR also
  touches this file. `work_queue_tools.rs` (464 → 547) was decomposed in this PR: the queue-edit
  sync hook moved to `exec_tool/work_queue_tools/pr_watch_sync.rs`.

## Limitations carried forward

- PR rows are read with the most recent subscribing project's credential, as the trunk watch
  already reads them (`docs/dev/todo/2026-11-22-github-inbox-reads-a-repository-with-one-projects-credential.md`).
- The watch reads github.com only, as the trunk watch does
  (`docs/dev/todo/2026-11-21-trunk-watch-reads-github-com-only.md`).
- A PR assigned by two queues of one owner is unsubscribed when either queue drops it; the other
  queue's next edit re-subscribes.
