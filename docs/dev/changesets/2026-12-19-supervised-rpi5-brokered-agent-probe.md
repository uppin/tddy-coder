# 2026-12-19 — Brokered ssh-agent discovery and key listing as the OS user
**Type:** Feature

Third node (`3/5`, Wave 2) of the `#supervised-rpi5` stack: `WellKnownAgentSockets`
and `WireProtocolAgentProbe` no longer `stat` or `connect` to `/run/user/<uid>`
in-process on a supervised host. When the daemon is supervised and `os_user` differs
from the daemon's own user, both route through `tddy_host_service::ssh_agent::brokered`,
which runs one `/bin/sh` probe script as `os_user` through `BackendUserRunner` /
`tddy-supervisor`: it checks the five well-known candidates in priority order
(`ssh-agent.socket`, `gnupg/S.gpg-agent.ssh`, `keyring/ssh`, `gcr/ssh`, `openssh_agent`),
runs `SSH_AUTH_SOCK=<candidate> ssh-add -l` on the first socket file, and prints a
sentinel-framed result preferring the first agent holding keys, else the first empty
reachable agent, else `TDDY_AGENT_NONE`. The parser (`parse_brokered_agent_probe`)
carries that into `BrokeredAgentProbeResult { socket, keys }`; a run that cannot happen
(refusing or unreachable supervisor) stays an `Err` naming the cause — never a fabricated
`NoAgent`. Same-user and unsupervised hosts keep the existing in-process wire-protocol
probe unchanged. The daemon installs its `BackendUserRunner` once at startup via
`ssh_agent::set_user_runner` in `mount_host.rs`, matching the `tmux::set_user_runner`
pattern; tests inject a runner per probe (`with_user_runner`) instead of global state.

Touched: `packages/tddy-host-service/src/ssh_agent/brokered.rs` (new, 295 production
lines), `packages/tddy-host-service/src/ssh_agent.rs` (routing in
`WireProtocolAgentProbe::brokered_identities` and `WellKnownAgentSockets::socket_for`),
`packages/tddy-daemon/src/runtime/mount_host.rs` (`set_user_runner`, 2 lines).
Tests: `brokered_agent_probe` 4/4 (key-holding `openssh_agent` wins, empty agent vs no
agent, refusal surfaces as `Err`), plus `brokered.rs` unit tests for the parser and the
script's candidate order. State B lives in
[host-tooling-probe.md](../../packages/tddy-host-service/docs/host-tooling-probe.md#the-ssh-agent)
and [clone-ssh-passphrase.md](../../ft/daemon/clone-ssh-passphrase.md#host-requirements).
Open measurements: `ssh_agent.rs` 529 → 614 production lines (already over the 500
budget at the base; the split is deferred — operator-notified, recorded in the wrap
report); `mount_host.rs` 534 → 536 (the 2 wiring lines; open record updated, still over
budget). No `docs/dev/todo/` entry resolved (the privileged-socket entry stays open for
the `AddHostKey` write side). Supervisor untouched: the diff names no coding agent.

Related PR: [#1251](https://github.com/uppin/tddy-coder/pull/1251).
Stack: `feature/supervised-rpi5/brokered-agent-probe` on `master` (predecessors
#1241/#1250 merged).
