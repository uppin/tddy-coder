# 2026-12-30 — `tddy-spawn` off `tddy-core`

**Type:** Refactor

PR #1603 (`#flat-t4` 50) takes `tddy-spawn` off the `tddy-core` facade, without a behaviour change.
The row `P342` leaves the allowlist.

- `tddy-spawn` names the owner of each value: `tddy-log/config` (`LogConfig`),
  `tddy-changeset/format` (the session directory), `tddy-toolcall/api` and `tddy-agent-backend/api`.
- `GITHUB_SOURCE_ENV` is declared in `tddy_toolcall_api::api::github_source`, and
  `PROVIDER_ROUTE_FILENAME` in `tddy_agent_backend_api::api::provider_route`. Neither is re-exported
  at its old path.
- The rule from `RUST_LOG`'s text to a level is `tddy_log_config::level_without_config`. The library
  reads no environment: `tddy-log` and `tddy-spawn` each read the variable and call it.

`tddy-spawn` still depends on `tddy-remote-shell` (row `P344`):
[follow-up](../todo/2026-12-30-flat-t4-spawn-remote-shell-port.md).
