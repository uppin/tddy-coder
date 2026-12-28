# 2026-12-28 — The LSP executor over the Tasks port

**Type:** Refactor

`register` and `TddyLspExecutor::with_fs` take an `Arc<dyn Tasks>` where they took a `TaskRegistry`;
the wiring caller builds the registry and passes it. The shared-server acceptance test runs its
servers on the `MemTasks` fake. (#1471, `#flat-ports` 1/16)
