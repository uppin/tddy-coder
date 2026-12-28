# 2026-12-28 — The task registry behind a Tasks port

**Type:** Refactor

Put `TaskRegistry` behind a `Tasks` port. The port's traits (`Tasks`, `TasksFactory`, `TaskBody`),
its vocabulary and the in-memory `MemTasks` fake live in the new contract part `contract/`
(`tddy-task-contract`); the stateful handle types (`TaskHandle`, `TaskContext`, `TaskChannel`,
`TaskLog`, `TaskStatus`, the terminal capture, the child-exit channel) moved to the new library
part `handle/` (`tddy-task-handle`). The `:api` re-exports both at their old paths. `TaskRegistry`
implements the port in `src/registry_port.rs`; the wiring crates build it and hand it to the LSP
chain as `Arc<dyn Tasks>`. Cut the four allowlist rows `P482`, `P484`, `P440`, `T70` — no
behaviour change. (#1471, `#flat-ports` 1/16)
