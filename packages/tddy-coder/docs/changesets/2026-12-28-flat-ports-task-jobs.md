# 2026-12-28 — The job runners on the Tasks port

**Type:** Refactor

The wiring injects the task source: `run_main` sets the session-actions
`TasksFactory`, the build executor and the BSP service take a `TaskRegistryFactory`, and the
full-workflow TUI registers the executor with it.
