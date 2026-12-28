# 2026-12-28 — The job runners on the Tasks port

**Type:** Refactor

The BSP service and the build CLI take an `Arc<dyn TasksFactory>`: each opened
session's catalog populate runs on a fresh task source from the factory, and each relayed build
hands the factory to `ExecuteOptions`. Tests populate through `MemTasks`. The allowlist row to
`tddy-task` is cut.
