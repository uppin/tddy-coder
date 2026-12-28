# 2026-12-28 — The job runners on the Tasks port

**Type:** Refactor

The blocking index run takes `&dyn Tasks` and spawns the
`SemanticIndexTask` with a `TaskSpec` through the port (#1471); the index-task tests spawn through
`MemTasks`. The allowlist row to `tddy-task` is cut.
