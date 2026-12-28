# 2026-12-28 — The job runners on the Tasks port

**Type:** Refactor

PR #1479 (`#flat-ports` 9/16, stack `task` position 2 of 3, on top of #1471) moves the crates that
run jobs as tasks onto the `Tasks` port, cutting the allowlist rows `P413` (`tddy-actions` →
`tddy-task`), `P427` (`tddy-bsp` → `tddy-task`), `P430` (`tddy-build` → `tddy-task`),
`P511` (`tddy-semantic-index` → `tddy-task`), `P522` (`tddy-session-catalog` → `tddy-task`) and
`P539` (`tddy-session-store` → `tddy-task`) without a behaviour change. Every crate now depends on
the port's `:api` (`//packages/tddy-task/api`); its tests run on the contract's `MemTasks` fake.

- The runtimes spawn through the port: `tddy-actions`' `PipelineRuntime` and `ProcessRuntime` take
  `&dyn Tasks` and build a `TaskSpec` instead of naming a registry; `tddy-build`'s `ExecuteOptions`
  carries an `Arc<dyn TasksFactory>` and every action's run spawns on a fresh registry from it;
  `tddy-bsp`'s service and build CLI take a `TasksFactory` and hand each session's catalog populate
  a fresh task source; `tddy-session-catalog`'s `open_and_populate_on` takes `&dyn Tasks`;
  `tddy-semantic-index`'s blocking index run takes `&dyn Tasks`.
- `tddy-session-store`'s static per-session registries are gone: `session_actions::runtime` holds
  one injected `TasksFactory` (`set_tasks_factory`, first registration wins) plus a per-session map
  of `Arc<dyn Tasks>`, so `wait` / `stop` reuse the one `start` spawned the job on. Skipping the
  injection is a structured `SessionActionsError::TasksNotInjected`, never a silent registry.
- The wiring injects `tddy_task::TaskRegistryFactory` in `tddy-daemon` (integrations, BSP mount),
  `tddy-coder` (session actions, the build executor, the BSP service, the full-workflow TUI),
  `tddy-tools-cli` (session actions, `build`), and `tddy-sandbox-app` (session actions);
  `tddy-vm`'s image build passes the factory to `ExecuteOptions::on`.

The port itself — the traits, the vocabulary, the fake and the handle types — is #1471's
[`packages/tddy-task/docs/tasks-port.md`](../../packages/tddy-task/docs/tasks-port.md).
