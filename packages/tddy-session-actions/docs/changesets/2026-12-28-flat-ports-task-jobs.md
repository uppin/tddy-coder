# 2026-12-28 — The job runners on the Tasks port

**Type:** Refactor

The session-action job runner polls and cancels through the session's
`Tasks` source (`session_tasks`) instead of a per-session registry, and its tests inject the
contract's `MemTasks` fake via `set_tasks_factory`.
