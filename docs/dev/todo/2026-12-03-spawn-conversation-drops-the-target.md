# 2026-12-03 — `spawn_conversation` silently drops a `target`

**Category:** Defect
**Source:** [`2026-12-03-target-key-check.md`](../changesets/2026-12-03-target-key-check.md) (`#target-key` 1/3), initial discovery

- `spawn_conversation` takes `SpawnConversationInput(pub StartSessionArgs)`
  (`packages/tddy-tools/src/server.rs:99-130`). `StartSessionArgs` accepts `target`, a derived-host id.
- But `conversation_spawn_handler.rs:82-106` (`packages/tddy-agent-launch/src/`) calls
  `args.into_request(...)`, and `into_request` does not map `target`
  (`packages/tddy-tool-engine/src/start_session_args.rs:245-292`). Only the project-home
  `StartSession` port resolves it, through `HostService::resolve_derived_host`
  (`packages/tddy-daemon-rpc/src/exec_tool/project_home/port.rs:124-157`).
- So an agent that asks `spawn_conversation` for a target gets a session on the serving host. No
  error is returned. The same holds for `forward_ssh_agent` once `#target-key` 1/3 lands: it has no
  meaning without a target, and the start refuses it with `INVALID_ARGUMENT`.
- **Why deferred:** this was found while mapping where the forwarding flag goes. Resolving a derived
  host from the conversation spawner needs a host-service port that the agent-launch handler is not
  given today. That is a separate seam, outside the key-check node's boundary.
- **Fix shape:** either resolve `target` in the handler through the same derived-host resolver, or
  refuse a non-empty `target` there with `INVALID_ARGUMENT` until it is resolved. Silently dropping
  it is the one wrong answer.
