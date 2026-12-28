# 2026-12-28 — The job runners on the Tasks port

**Type:** Refactor

`SessionCatalog::open_and_populate_on` takes `&dyn Tasks` instead of a
`TaskRegistry` and spawns the populate scan with a `TaskSpec` through the port (#1471); the
catalog tests populate through `MemTasks`. The allowlist row to `tddy-task` is cut.
