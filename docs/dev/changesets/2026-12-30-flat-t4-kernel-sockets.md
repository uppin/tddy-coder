# 2026-12-30 — the agent roster and split sessions leave the daemon kernel

**Type:** Refactor

PR #1608 (`#flat-t4` 65) cuts the allowlist rows `P261` (`tddy-session-agents` → `tddy-daemon-kernel`)
and `P321` (`tddy-session-split` → `tddy-daemon-kernel`) without a behaviour change.

- The two crates name the kernel's `:api`, config and privilege libraries, and the owners of the items
  the kernel only passed on.
- The kernel's `:api` gains `AgentToolSocketBinder`; `AgentToolSockets` implements it.
- `daemon_hook_urls` moves to `tddy-daemon-kernel-config`.
- `UserDirs`, `AgentActivitySink`, `AgentActivity` and `ConversationFrameFeed` are injected.
  `resolve_exec_tool_worktree[_for_user]` and `find_registered_project` take `&dyn UserDirs`;
  `start_workspace_session_on` takes `RegisteredProjects`.
- `agent_session_status_inference_unit` moves to the `tddy-session-agents` wiring part.

## Decisions

- The hook URLs are rules over `DaemonConfig`, so they go to the config library: an interface holds no
  behaviour.
- `AgentToolSocketBinder` has one method, the only thing the two crates ask for.
- `tddy-agent-launch`, `tddy-session-lifecycle` and `tddy-daemon-rpc` still hold the kernel and pass
  `&OsUserDirs` at the call.
- Files already over 500 production lines grew by one to five signature lines; each record in
  `packages/*/docs/code-issues/` carries the measurement.
