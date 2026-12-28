# 2026-12-28 — The job runners on the Tasks port

**Type:** Refactor

The static per-session `TaskRegistry` map in `session_actions::runtime`
is replaced by the `Tasks` port (#1471): one `TasksFactory` injected by the wiring
(`set_tasks_factory`, first registration wins) plus one `Arc<dyn Tasks>` per canonical session
directory, so `wait` / `stop` reuse the one `start` spawned the job on. Running without an
injection is a structured `SessionActionsError::TasksNotInjected`. `cancel_task_in_registry` is
renamed `cancel_task_on` and `session_task_registry` is now `session_tasks`. The allowlist row to
`tddy-task` is cut.
