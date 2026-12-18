# PRD: Brokered SSH-Agent Socket Discovery and Probing as OS User

**Status**: Draft (`1-WIP`)
**Date**: 2026-12-15
**Product Area**: `daemon`
**Related Changeset**: [2026-12-15-supervised-rpi5-brokered-agent-probe.md](../../../dev/1-WIP/2026-12-15-supervised-rpi5-brokered-agent-probe.md)
**Streak**: `#supervised-rpi5` (`3/5`)

## Problem

On a default supervised install (`DAEMON_USER=tddy` != mapped `os_user=mantas`), `/run/user/<uid>` is owned by `mantas:mantas` with mode `0700`. `WellKnownAgentSockets::socket_for` and `WireProtocolAgentProbe::probe` (`packages/tddy-host-service/src/ssh_agent.rs`) execute in-process as `tddy`:

1. `runtime_dir_agent_candidates_on` hits `PermissionDenied` on all 5 candidate paths under `/run/user/<uid>` and falls back to returning the 1st candidate (`/run/user/<uid>/ssh-agent.socket`), even when the user's real agent is `/run/user/<uid>/openssh_agent` (Debian/RPi OS Bookworm).
2. `WireProtocolAgentProbe` tries `UnixStream::connect` as `tddy` and fails with `Permission denied`, so `GetHostTooling` always reports `ssh_agent: Failed` on a fresh supervised host.
3. All 8 production call sites of `WellKnownAgentSockets` (`ClonePlanner`, `SettlingGitKeyGate`, `git_remote_ssh_env_for`, `AddHostKey`, `target_start_agent`, etc.) receive the nonexistent first candidate instead of the user's live agent socket, causing clone and session-start key settlement to fail with `KeyRefusal::NoAgent`.

## Goals

- Broker ssh-agent candidate discovery and identity listing as `os_user` through `BackendUserRunner` / `tddy-supervisor` whenever the daemon is supervised and `os_user` differs from the daemon's own user.
- Preserve the exact candidate priority order (first agent holding keys > first empty reachable agent > none) and fingerprint output format (`SHA256:...` + comments).
- Wire the daemon's `BackendUserRunner` into `tddy-host-service::ssh_agent` at daemon startup (matching the `tddy_cli_sessions::tmux::set_user_runner` pattern) so all 8 call sites of `WellKnownAgentSockets` work automatically on supervised hosts, while also supporting explicit injection for tests.

## Non-Goals

- Implementing privileged key-loading (`AddHostKey` write side — tracked in `docs/dev/todo/2026-09-06-loading-a-key-needs-a-privileged-socket-path.md`, which remains open).
- Changing same-user / unsupervised direct Unix-socket wire-protocol probing.

## Requirements

1. **Brokered candidate discovery (`WellKnownAgentSockets`)**:
   - When a supervised `BackendUserRunner` is configured AND `os_user` differs from the daemon's own effective uid, `socket_for(os_user)` probes the 5 well-known `/run/user/<uid>/*` candidates **as `os_user`** in one brokered run (using `ssh-add -l` with each candidate as `SSH_AUTH_SOCK` if `[ -S "$p" ]`).
   - Returns the first candidate that holds keys (`exit 0`); otherwise the first candidate that answers with no keys (`exit 1` with `"no identities"` / empty list); otherwise `Ok(None)` if no candidate socket exists or answers; or `Err(...)` if the brokered command itself cannot execute.
   - When unsupervised or when `os_user` is the daemon's own user, keeps the existing in-process `DiskFs` + wire-protocol probe unchanged.
2. **Brokered identity listing (`WireProtocolAgentProbe` / `SshAgentProbe`)**:
   - When supervised and `os_user != daemon_user`, `probe(os_user)` runs the brokered probe as `os_user`, parsing `ssh-add -l` output into `AgentProbe::Reachable(Vec<AgentKey>)` (including empty list when `ssh-add -l` reports `"The agent has no identities."`), `AgentProbe::NoAgent` when no candidate socket exists, or `Err` on transport/broker refusal.
3. **Process-wide + injectable wiring**:
   - `tddy_host_service::ssh_agent::set_user_runner(BackendUserRunner)` installs the daemon's runner once at startup (`packages/tddy-daemon/src/runtime/mount_host.rs`, alongside `tmux::set_user_runner`).
   - `WellKnownAgentSockets::with_user_runner(Arc<dyn BrokeredUserRunner>)` and `WireProtocolAgentProbe::with_user_runner(...)` allow deterministic unit/integration testing without mutating global state.

## Acceptance Criteria

- With a supervised `BrokeredUserRunner` where `/run/user/<uid>/ssh-agent.socket` is absent/unreachable and `/run/user/<uid>/openssh_agent` holds a key, `WellKnownAgentSockets` returns `Ok(Some("/run/user/<uid>/openssh_agent"))` without touching `/run/user/<uid>` in-process.
- With a supervised `BrokeredUserRunner`, `WireProtocolAgentProbe::probe` returns `Ok(AgentProbe::Reachable([key]))` when the user's agent holds a key, `Ok(AgentProbe::Reachable([]))` when the agent is empty, and `Ok(AgentProbe::NoAgent)` when no agent socket exists.
- When the brokered runner fails (e.g. supervisor refused or unreachable), both `socket_for` and `probe` return `Err(...)` naming the refusal rather than fabricating `NoAgent`.
