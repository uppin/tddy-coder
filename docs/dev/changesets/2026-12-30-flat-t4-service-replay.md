# 2026-12-30 — The transcript replay is a library, and three callers leave tddy-service

**Type:** Refactor

PR #1600 (`#flat-t4` 35) cuts the allowlist rows `P118` (`tddy-daemon-livekit`), `P253`
(`tddy-session-activity`) and `P267` (`tddy-session-agents`), each an edge to `tddy-service`.

- `packages/tddy-service/acp` (`tddy-service-acp`, contract) generates the messages of
  `tddy.acp.v1`. `tddy-service-interface` generates `AcpService` and its server over them.
- `packages/tddy-service/replay` (`tddy-service-replay`, library) holds `acp_replay`,
  `subagent_conversation_replay` and `convert_acp`. Every file access goes through the `Fs` port.
- `tool_use_detail` is in `tddy_changeset_format::agent_activity`.
- `tddy_service_interface::agent_activity` maps an activity record onto its wire message.
- No re-export is left at the old paths.

## Decisions

- The replay is a library, not a port: it reads and folds, so an `api` may not hold it, and it keeps
  nothing between calls.
- It is a part of `tddy-service`, not of `tddy-session-activity`: `tddy-coder` uses it too.
- The ACP messages are a contract part, because a library may not depend on an interface.
- `tddy-service` keeps `tddy-fs-contract`, which `terminal_service.rs` uses. The plan listed it for
  removal.
- `truncate_description` still cuts at a byte offset and moves unchanged; a refactor changes no
  behaviour.

Durable reference: [`tddy-service-replay`](../../../packages/tddy-service/replay/README.md),
[`flat-dependencies.md`](../guides/flat-dependencies.md).
