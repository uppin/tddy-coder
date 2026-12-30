# 2026-12-30 — Presenter off the workflow engine, the log sink and the agent skills

**Type:** Refactor

PR #1609 (`#flat-t4` 56) takes `tddy-presenter` off three implementations, without a behaviour
change. The rows `P215`, `P219` and `P590` leave the allowlist, and the presenter has no deep
dependency left.

- `tddy-workflow-engine/api` holds `WorkflowRecipe` and the ports `WorkflowEngines` and `WorkflowRuns`.
  `orchestration_system_prompt` and `orchestration_hints` leave the trait for free functions of the
  engine: they compose a prompt and a permission set, and no recipe overrode either.
- `tddy-log/api` holds `SessionLogs`; `ProcessLog` implements it.
- `tddy-agent-skills/start-slash` is a library part with the `/start-<recipe>` grammar.
- Whoever builds a `Presenter` passes a `WorkflowHost`; a missing engine or log sink does not compile.
- The two agent-session tests run over the real controller in `tddy-presenter/whole/wiring-tests`.
- `SHIPPED_WORKFLOW_RECIPE_CLI_NAMES` moved unchanged. It lists the same names as
  `SUPPORTED_RECIPE_NAMES` of `tddy-workflow-recipes`' interface; joining them is left for later.

Durable reference: [presenter architecture](../../../packages/tddy-presenter/docs/architecture.md),
[engine architecture](../../../packages/tddy-workflow-engine/docs/architecture.md).
