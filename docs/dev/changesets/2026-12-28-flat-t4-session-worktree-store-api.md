# 2026-12-28 — Session and subagent worktrees are reached through ports (`#flat-t4` 9)

**Type:** Refactor

- Eight deep → deep edges are gone (rows P163, P175, P217, P276, P396, P521, T45, T51). No behaviour changes.
- `tddy-session-worktree` has an `api` with the `HeadReader` port; the presenter takes the reader by injection.
- `tddy-subagent-worktree`'s `api` gained `ConversationCalls`, `SUBAGENT_WORKTREES_DIR` and `WORKTREE_CHANGE_KEY`;
  the daemon sandbox no longer runs git for a conversation.
- `ActionSummaryLister` in `tddy-session-store`'s `api` serves the session catalog.
- The per-PR document paths are `tddy_workflow::pr_docs`; `count_divergence` is `tddy_git`'s.
- The `pr_stack_*` suites are in `tddy-work-queue/tests`; the suites that need a second deep module are in
  `whole/wiring-tests` parts.
- `tddy-core` names `tddy-session-worktree`'s items one by one instead of re-exporting it whole, and adds no path.
- P514 (`tddy-session-actions` → `tddy-session-store`) stays: it needs `tddy-actions`' `api` first.
