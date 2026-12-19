# 2026-12-19 — Install the ssh-agent brokered runner at daemon startup

**Type:** Feature

`mount_host.rs` installs the daemon's `BackendUserRunner` into
`tddy_host_service::ssh_agent` once at startup (`set_user_runner`, next to the
`tmux::set_user_runner` call), so `WellKnownAgentSockets` and `WireProtocolAgentProbe`
can broker ssh-agent discovery and key listing as the host's OS user on supervised
hosts instead of failing on `0700` `/run/user/<uid>` in-process. Two wiring lines;
no behaviour of its own.

Cross-package record: [2026-12-19-supervised-rpi5-brokered-agent-probe](../../../../docs/dev/changesets/2026-12-19-supervised-rpi5-brokered-agent-probe.md).
Package records: `tddy-host-service`, `tddy-daemon`.

Covered by the `tddy-host-service` brokered probe suite (`./test -p tddy-host-service
-p tddy-daemon`, clippy `-D warnings`). Open measurement: `mount_host.rs`
534 → 536 production lines (the 2 wiring lines; record updated, still over budget).
