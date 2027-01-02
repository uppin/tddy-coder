# 2027-01-02 — `tddy-tools` leaves `tddy-core`

**Type:** Refactor (#1714, `#flat-t4` 69a)

- `tddy-tools` names interfaces, libraries and contracts only. Allowlist row P373 is cut.
- `ToolcallClient` is in `tddy-toolcall/api` (`SocketToolcallClient` implements it); `SessionDirActions` is in
  `tddy-session-store/api` (`FsSessionActionEngine` implements it). `tddy-tools-cli` installs both at startup.
- The session pointer is a library part, `tddy-agent-backend/session-pointer`; `tddy_agent_backend::session_pointer` names it.
- The client wire shapes and `restructure_tools_enabled` are in `tddy-toolcall/api`, the session-action gate in
  `tddy-session-store/api`.
- No command, MCP tool, wire payload or exit code changes.

To give `tddy-tools` something that acts: add a method to one of the two ports (or a port to `HostPorts`) and implement it
in its owner; `tddy-tools-cli/src/main.rs` installs it.
