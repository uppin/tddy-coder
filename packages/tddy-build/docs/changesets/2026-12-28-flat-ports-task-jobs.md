# 2026-12-28 — The job runners on the Tasks port

**Type:** Refactor

The build executor takes its task source through the port (#1471):
`ExecuteOptions` carries an `Arc<dyn TasksFactory>`, `on` takes it beside the `Fs` port, and every
action's run spawns on a fresh registry from it. The engine's tests spawn actions through
`MemTasks`. The allowlist row to `tddy-task` is cut.
