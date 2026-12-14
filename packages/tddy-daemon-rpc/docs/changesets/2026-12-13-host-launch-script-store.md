# 2026-12-13 — Launch script tools over the roster

**Type:** Feature

`DaemonHostTools` implements the three launch-script tools: each verifies the
host is on the project-home session's roster, then puts, reads or exemplifies
through `HostRoster`. Answers carry `name`, `body`, `sha256` and
`updated_unix_ms`; the example answers `body` with its `kind`. Covered by
`tests/host_tools_acceptance.rs`; the offered-tools list in
`project_home_session_tools_acceptance.rs` names the three new tools.

Cross-package record:
[`2026-12-13-host-launch-script-store`](../../../../docs/dev/changesets/2026-12-13-host-launch-script-store.md).
