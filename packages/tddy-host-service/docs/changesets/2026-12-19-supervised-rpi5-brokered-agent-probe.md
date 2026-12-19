# 2026-12-19 — Brokered ssh-agent discovery and key listing as the OS user

**Type:** Feature

On a supervised host the daemon runs as its own service user and may neither `stat`
nor `connect` to `/run/user/<uid>` (`0700`), so in-process ssh-agent probing always
failed cross-user. The new `ssh_agent/brokered.rs` submodule runs one `/bin/sh` probe
script as `os_user` through the injected or process-global `BrokeredUserRunner`: the
script walks the five well-known candidates in priority order (`ssh-agent.socket`,
`gnupg/S.gpg-agent.ssh`, `keyring/ssh`, `gcr/ssh`, `openssh_agent`), emits the first
key-holding agent's socket plus `ssh-add -l` lines (or the first empty reachable agent,
or `TDDY_AGENT_NONE`), and `parse_brokered_agent_probe` turns the sentinel-framed
stdout into `BrokeredAgentProbeResult`. `WellKnownAgentSockets::socket_for` and
`WireProtocolAgentProbe::identities` route supervised cross-user lookups there and keep
the direct in-process wire-protocol probe for same-user and unsupervised hosts; a
refused or unreachable run returns `Err`, never a fabricated negative finding.

State B lives in [host-tooling-probe.md](../host-tooling-probe.md#the-ssh-agent)
(supervised brokered discovery alongside the direct path).

Cross-package record: [2026-12-19-supervised-rpi5-brokered-agent-probe](../../../../docs/dev/changesets/2026-12-19-supervised-rpi5-brokered-agent-probe.md).
Package records: `tddy-host-service`, `tddy-daemon`.

Covered by `tests/brokered_agent_probe.rs` 4/4 and the `brokered.rs` parser/script
unit tests (`./test -p tddy-host-service -p tddy-daemon`, clippy `-D warnings`).
Open measurement: `ssh_agent.rs` 529 → 614 production lines (over the 500 budget
before and after; split deferred — operator-notified, recorded in the wrap report).
