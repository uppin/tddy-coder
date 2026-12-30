# 2026-12-30 — The step runner and session files move to the workflow engine

**Type:** Refactor

PR #1597 (`#flat-t4` 36) takes three deep modules off `tddy-graph`'s implementation by moving its
behaviour out, without a behaviour change. The rows `P584` (`tddy-changeset`), `P597`
(`tddy-workflow-engine`) and `T72` (`tddy-presenter`) leave the allowlist.

- `FlowRunner` and `FileSessionStorage` moved into `tddy-workflow-engine`, the only crate whose
  production code used them.
- `tddy-graph` keeps the vocabulary (`Context`, `Graph`, `Session`) and the `Task`, `RunnerHooks` and
  `SessionStorage` ports, does no I/O, and changes class from deep module to contract.
- `tddy_core::workflow::{runner, session}` resolve as before; nothing new has to be injected.

The behaviour went to its only user instead of behind a storage and a runner port: with ports, every
`WorkflowEngine::with_fs` call would have had to be handed the implementations, in `tddy-coder` and
`tddy-presenter`, deep modules themselves.

Durable reference: [`tddy-workflow-engine` architecture](../../../packages/tddy-workflow-engine/docs/architecture.md),
[`flat-dependencies.md` § Corrections](../guides/flat-dependencies.md#corrections).
