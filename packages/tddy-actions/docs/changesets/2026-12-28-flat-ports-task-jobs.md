# 2026-12-28 — The job runners on the Tasks port

**Type:** Refactor

The `PipelineRuntime` and `ProcessRuntime` spawn through the `Tasks` port
(#1471): they take `&dyn Tasks` and build a `TaskSpec` instead of naming a `TaskRegistry`, and
their tests run on the contract's `MemTasks` fake. The allowlist row to `tddy-task` is cut.
