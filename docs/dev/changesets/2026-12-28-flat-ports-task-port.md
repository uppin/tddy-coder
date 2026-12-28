# 2026-12-28 — The task registry behind a Tasks port

**Type:** Refactor

PR #1471 (`#flat-ports` 1/16) puts `TaskRegistry` behind a `Tasks` port and moves the LSP chain
onto it, cutting the allowlist rows `P482` (`tddy-lsp` → `tddy-task`), `P484`
(`tddy-lsp-executor` → `tddy-task`), `P440` (`tddy-code-restructuring` → `tddy-task`) and `T70`
(`tddy-zed-extensions` → `tddy-task`) without a behaviour change.

- `tddy-task` gains two parts: the contract `tddy-task/contract` (`tddy-task-contract`), which owns
  the port traits (`Tasks`, `TasksFactory`, `TaskBody`), the port's vocabulary and the in-memory
  `MemTasks` fake; and the library `tddy-task/handle` (`tddy-task-handle`), which holds the
  stateful types (`TaskHandle`, `TaskContext`, `TaskChannel`, `TaskLog`, `TaskStatus`, the terminal
  capture, the child-exit channel). The `:api` re-exports both at their old paths. `TaskRegistry`
  implements the port in `src/registry_port.rs`; the file-length gate put it there
  (502 → 441 production lines in `registry.rs`, 73 in the new module).
- The LSP chain holds the port, never the registry: `tddy-lsp`'s `LspRegistry` takes
  `Arc<dyn Tasks>` and its tests run against the fake; `tddy-lsp-executor`'s `register` and
  `TddyLspExecutor::with_fs` take the port; `tddy-code-restructuring`'s restructure runs take an
  `Arc<dyn TasksFactory>` parameter; `tddy-zed-extensions`' language-server suite runs on the fake.
- The wiring builds and injects: `tddy-daemon` and `tddy-sandbox-app` cast their registries to
  `Arc<dyn Tasks>` when mounting the LSP executor, `tddy-tools-cli` passes a `TaskRegistryFactory`
  to a cold restructure run, `tddy-tools` threads the factory down to it, and
  `tddy-index-daemon` builds its `LspRegistry` over one (its tests keep the real registry, under
  its pre-existing `tddy-task` row).

The durable port reference is [`packages/tddy-task/docs/tasks-port.md`](../../packages/tddy-task/docs/tasks-port.md).
