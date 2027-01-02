# 2027-01-02 — `tddy-tools` owns its agent roster and is given the session tool client

**Type:** Refactor (#1715, `#flat-t4` 69b)

- `tddy-tools` names neither `tddy-discovery` nor `tddy-session-tool-client`, only their interfaces. Allowlist rows P374 and P380 are cut.
- The live agent roster and the subagent conversation runtime are `tddy_tools::session_agents` and `tddy_tools::subagent_runtime`.
- `SessionToolClient` and `ConversationWorktrees` are in `tddy-session-tool-client/api` (`SessionToolFacilitatingDaemon`
  implements them); `DefinedAgents` is in `tddy-discovery/api` (`QueuedDefinedAgents` implements it). `tddy-tools-cli` installs both.
- The provider queue is `tddy_discovery::provider_queue`.
- No command, MCP tool or wire payload changes. Log targets follow the code: `tddy_tools::session_agents`,
  `tddy_tools::subagent_runtime`, `tddy_discovery::provider_queue`.

To reach the daemon from `tddy-tools`, add a method to `SessionToolClient` and implement it in `tddy-session-tool-client`.
