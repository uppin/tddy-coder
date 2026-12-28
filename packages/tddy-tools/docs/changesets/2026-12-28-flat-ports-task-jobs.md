# 2026-12-28 — The job runners on the Tasks port

**Type:** Refactor

The session-action jobs acceptance injects the contract's `MemTasks` fake via
`set_tasks_factory` before each scenario runs its jobs.
