# 2026-12-28 — Restructure runs take a TasksFactory

**Type:** Refactor

`run`, `run_with_installed` and `run_with_extensions` take an `Arc<dyn TasksFactory>` parameter and
start their language servers through `new_tasks()`; the crate no longer names `TaskRegistry`. The
CLIs pass the factory; the tests under `tests/harness/` run against the `MemTasks` fake.
(#1471, `#flat-ports` 1/16)
