# 2026-12-30 — Coding-agent specs and subagent behind the agent-backend and discovery apis

**Type:** Refactor

PR #1583 (`#flat-t4` 18) cuts the allowlist rows `P86` (`tddy-coding-agent-specs` ->
`tddy-agent-backend`), `P87` (`tddy-coding-subagent` -> `tddy-agent-backend`) and `P89`
(`tddy-coding-subagent` -> `tddy-discovery`) without a behaviour change.

- `tddy-agent-backend/api` holds the stream-adapter, launch-adapter, ACP-hooks and headless-renderer
  ports with their values and name lists, the ACP conversation values, the `ConversationDriver` port
  and the provider-route support values.
- The hooks codec is the library part `tddy-agent-backend/hooks`; `agent_env` is in the `spawn-env`
  part. `tddy-agent-backend` re-exports both.
- `FieldEq` and `FieldPath` are in `tddy-usage/api`, re-exported by `tddy-usage`.
- `SpecHeadlessRenderer::new` takes the two adapter registries as ports.
- `CodingAgentSession` takes an opened conversation (`with_conversation`, `over`);
  `tddy-session-agents` spawns and opens the driver (`open_acp_conversation`) and reads the harness
  profiles for the agent catalog (`coding_agent_defs_from`).
- The suites that drive a real driver or renderer run in each crate's `whole/wiring-tests`.

Durable reference: [subagent architecture](../../../packages/tddy-coding-subagent/docs/architecture.md),
[backend architecture](../../../packages/tddy-agent-backend/docs/architecture.md),
[`flat-dependencies.md`](../guides/flat-dependencies.md).
