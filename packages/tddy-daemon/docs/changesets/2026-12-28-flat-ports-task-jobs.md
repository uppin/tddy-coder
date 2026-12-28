# 2026-12-28 — The job runners on the Tasks port

**Type:** Refactor

The wiring injects `tddy_task::TaskRegistryFactory` as the session-actions
`TasksFactory` at registry construction and hands the factory to the BSP service mount.
