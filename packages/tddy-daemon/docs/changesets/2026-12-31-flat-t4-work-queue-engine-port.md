# 2026-12-31 — The daemon injects the work queue engine

**Type:** Refactor

- `runtime/mount.rs` attaches `LocalWorkQueueEngine` before any watcher or follower starts.

Node n72b of `#flat-t4` (#1634).
