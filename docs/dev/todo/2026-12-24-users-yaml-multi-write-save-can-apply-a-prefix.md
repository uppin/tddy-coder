# 2026-12-24 — `users.yaml`: a save written in several `write` calls can apply a line-aligned prefix

**Category:** Future enhancement
**Source:** `fix/flaky-supervisor-and-muse-argv` — the blank-file rule in `users_watch.rs`

## Why it was deferred

The watcher now ignores a blank `users.yaml` (a truncating save's first instant). A file larger than
one `write(2)` could still be observed part-written: a prefix cut at a line boundary is valid YAML, so
the watcher would apply the first rows as the mapping until the final write's own event brings the
rest. `users.yaml` is a few lines (at most 15 distinct OS users) and every common writer — `cp`,
`std::fs::write`, an editor — writes it in one call, so the window is not reachable in practice.

## What would close it

Act on a change only when the writer is done: on Linux, react to inotify `IN_CLOSE_WRITE`
(`notify::EventKind::Access(AccessKind::Close(AccessMode::Write))`, which `users_watch.rs` currently
drops with every other `Access` event) and to a rename into place; keep ignoring the `Open`/read
accesses that made the watch re-trigger itself. macOS (FSEvents) has no close-write event, so there it
stays as today.
