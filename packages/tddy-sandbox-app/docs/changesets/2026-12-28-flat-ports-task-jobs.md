# 2026-12-28 — The job runners on the Tasks port

**Type:** Refactor

The app injects the session-actions `TasksFactory`
(`tddy_task::TaskRegistryFactory`) at startup, so session actions it serves run on its own task
sources.
