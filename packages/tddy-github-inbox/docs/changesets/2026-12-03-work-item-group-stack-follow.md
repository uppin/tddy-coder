# 2026-12-03 — Work item group stack follow

**Type:** Feature
**PR:** [#1110](https://github.com/uppin/tddy-coder/pull/1110) (`#pr-groups` 4/5)

The inbox watches a registered GitHub stack as a row and revalidates it on its own cadence (see
[the cross-package entry](../../../../../docs/dev/changesets/2026-12-03-work-item-group-stack-follow.md)):

- `RowKey::Stack { number }` and `EventKind::Stack`; the row's parse arm is one line over
  `tddy_github::stacks::parse_stack`; `GithubInbox::stack(repo, number)` reads it
  (`Cached<GithubStack>`), `NotFound` meaning GitHub has no such stack.
- `GithubInbox::watch_stack(repo, number, now_unix_ms) -> StackWatch`: the guard keeps the stack on
  the repo's poll list (`RepoState.watched_stacks`) while held; dropping the last watch takes it
  off and clears the cadence, so a later watch anchors fresh.
- The stack cadence (`STACK_POLL_INTERVAL_MS`, 60 s): anchored one interval after the watch's
  `now_unix_ms`, re-anchored by every poll, paused while the quota is below the floor (`Pacing`
  gained `stacks_due_at`, `stack_watched`, `stacks_unwatched`, and `next_due` wakes for it). Each
  poll revalidates the row with its stored ETag; a change is announced once as an `EventKind::Stack`
  event, a `304` costs nothing, and a stack GitHub no longer has invalidates its row so the next
  read answers gone.

Acceptance: `tests/stack_rows_acceptance.rs` (4).
