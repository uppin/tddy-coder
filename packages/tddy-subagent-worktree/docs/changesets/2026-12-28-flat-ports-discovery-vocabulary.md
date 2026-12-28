# 2026-12-28 — The worktree's sync and reset values get an api

**Type:** Refactor

- The crate gains its `:api` (`tddy_subagent_worktree_api`, built from `api/`): what one
  mutating tool call changed (`WorktreeChange` with its file and line counts), where a reset
  goes and what it did (`ResetTarget`, `WorktreeReset`), and what a sync merged (`WorktreeSync`,
  `SyncOutcome` with its subjects and path bound). The git work — creating, committing,
  pulling, resetting, syncing — stays in the implementation, which re-exports the interface at
  the old paths.
- `tddy-discovery`'s new interface depends on this one: a conversation's rewind and sync speak
  in these values, so a caller names them without reaching the worktree implementation.

Node p6 of `#flat-ports` (#1476).
