# 2027-01-02 — the agent roster and conversation runtime are this crate's

**Type:** Refactor

- `session_agents` (the live roster) and `subagent_runtime` (the open conversations) moved here from `tddy-discovery`.
- `session_ports::install_session_tool_client` and `session_ports::install_defined_agents`, once at startup, hand this crate the
  session tool client and the runner of the agents defined in this process. A use without an installation is an error.
- The `session_tool_client` re-export is gone; name `tddy-session-tool-client` or its `:api`.
