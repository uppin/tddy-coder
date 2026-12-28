# 2026-12-28 — The LSP registry over the Tasks port

**Type:** Refactor

`LspRegistry` now holds an `Arc<dyn Tasks>` instead of a concrete `TaskRegistry`, and its tests run
against the `MemTasks` fake from `tddy-task-contract`; spawning goes through
`Tasks::spawn_with(Box<dyn TaskBody>, TaskSpec)`. Server lifecycle (get-or-spawn by key, idle
reaping, cancellation) is unchanged. (#1471, `#flat-ports` 1/16)
