# 2026-12-05 — A codebase-connection announcement no longer holds the discovery tick

**Type:** Fix · **PR:** #1136 (`#bounds` 4/13)

`CodebaseConnectionWatcher::offer` hands each announcement to the watcher's one ordered delivery thread and waits at most `OFFER_WAIT` (250 ms) for it. A subscriber that answers quickly still completes inside the call, so the watcher's synchronous behaviour is unchanged for it; a subscriber delivering over a slow network (an operator chat channel) finishes in order in the background instead of holding the discovery tick — and a runtime worker — until it answers. The announcement text and activity constructors (`codebase_connection_text`, `codebase_connection_activity`, `unreachable_host_activity`, `DEFAULT_DISCONNECT_DEBOUNCE_MS`) live in `src/codebase_connection_activity.rs`, re-exported from `codebase_connection` for outside callers; `src/codebase_connection.rs` is 486 production lines.

Cross-package account: [docs/dev/changesets/2026-12-05-bounds-discovery-tick.md](../../../../docs/dev/changesets/2026-12-05-bounds-discovery-tick.md).
