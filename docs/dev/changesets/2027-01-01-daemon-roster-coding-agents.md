# 2027-01-01 — The daemon's agent roster reads the coding agents the daemon loaded

**Type:** Bug fix (#1679)

- `DaemonSessionHost::new` builds its roster store over the coding agents it is given
  (`tddy-session-lifecycle`, `default_session_agent_rosters`). It built it over an empty registry, so a
  running daemon answered a coding agent's roster row with an empty `transport` and `permission_policy`.
- New suite `packages/tddy-daemon/tests/session_agent_roster_wiring_acceptance.rs`: it builds the
  daemon with `runtime::build` and reads the rows over `ListSessionAgents`.
