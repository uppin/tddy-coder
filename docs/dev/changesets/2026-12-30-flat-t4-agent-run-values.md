# 2026-12-30 — The session roster takes its conversation drivers as a port

**Type:** Refactor

PR #1604 (`#flat-t4` 60) cuts the allowlist rows `P257` (`tddy-session-agents` ->
`tddy-agent-backend`) and `P260` (`tddy-session-agents` -> `tddy-core`), without a behaviour change.

- `tddy-agent-backend/api` holds the `ConversationDrivers` port: headless, over a command, over a
  stream. `LocalConversationDrivers` in `tddy-agent-backend` implements it over the ACP and headless
  drivers. `AcpOpenError` says whether the agent or its session failed, so the roster keeps its three
  error texts.
- `AgentRoster::coding_agent_launcher` is an `Option<CodingAgentStarter>`: the launcher and the
  drivers are wired together or not at all.
- `tddy-session-agents` takes its values from `tddy-changeset/api`, `tddy-session-store/api`,
  `tddy-agent-backend/api` and `tddy-session-activity-rules`.
- The headless CLI suite runs in the new `tddy-session-agents/whole/wiring-tests`.
- `tddy-session-lifecycle` builds `LocalConversationDrivers` through its `tddy-core` edge (`P286`):
  see [the todo entry](../todo/2026-12-30-conversation-drivers-are-built-in-session-lifecycle.md).

Durable reference: [`session-agent-roster.md`](../../../packages/tddy-session-agents/docs/session-agent-roster.md),
[`tddy-agent-backend` architecture](../../../packages/tddy-agent-backend/docs/architecture.md),
[`flat-dependencies.md`](../guides/flat-dependencies.md).
