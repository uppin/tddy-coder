# 2026-12-04 — The daemon mounts the task store and restores kept tasks at start

**Type:** Feature

The daemon's shared task registry is built with a `TaskStore` over the `tddy-fs` port at
`<tddy data dir>/tasks` and handed to `CliSessionManager::with_task_registry`; `restore_kept()` runs
at the runtime mount, before anything serves, so the kept tasks of the last run — and their line
logs — are back when the first request arrives. A kept task that was still running when the daemon
stopped is restored `Failed { "daemon restarted" }`.
