# Changeset: Brokered SSH-Agent Socket Discovery and Probing as OS User

**Status**: 1-WIP
**Date**: 2026-12-15
**PR**: [#1251](https://github.com/uppin/tddy-coder/pull/1251)
**Branch**: `feature/supervised-rpi5/brokered-agent-probe`
**Base**: `feature/supervised-rpi5/probe-exit-status-and-ssh-config`
**Complexity**: Medium (4 — new brokered probe submodule in `tddy-host-service` + parser + daemon startup wiring)
**Snapshot mode:** full
**Affected Packages**: `tddy-host-service`, `tddy-daemon`
**Related Feature Documentation**:
- [PRD-2026-12-15-supervised-rpi5-brokered-agent-probe.md](../../ft/daemon/1-WIP/PRD-2026-12-15-supervised-rpi5-brokered-agent-probe.md)
- [clone-ssh-passphrase.md](../../ft/daemon/clone-ssh-passphrase.md)

## Initial Discovery

- [2026-12-15-supervised-rpi5-brokered-agent-probe-initial-discovery.md](./2026-12-15-supervised-rpi5-brokered-agent-probe-initial-discovery.md)

## Prerequisites

- [2026-09-06-loading-a-key-needs-a-privileged-socket-path.md](../todo/2026-09-06-loading-a-key-needs-a-privileged-socket-path.md) — ⚠ DURING: this node resolves the read/discovery half (finding and listing keys in `os_user`'s `/run/user/<uid>` ssh-agent on a supervised host); the `AddHostKey` write side remains open in that record.
- Depends on `n1` (`feature/supervised-rpi5/relayed-shell-io`) for `OsUserShell` `PATH` and `UserRunOutput.stderr`.
- No open `packages/*/docs/code-issues/` item is claimed or breached.

## Responsibility

Enable `WellKnownAgentSockets` and `WireProtocolAgentProbe` to discover and list keys from an OS user's `/run/user/<uid>/*` ssh-agent on a supervised host by brokering the check as `os_user` through `tddy-spawn::brokered_user_runner`, and wire the daemon's runner once at startup.

## Boundaries

- **Owns**:
  - `packages/tddy-host-service/src/ssh_agent/brokered.rs` (new submodule: shell probe script builder, `ssh-add -l` output parser into `AgentKey`, candidate selection over brokered output, `set_user_runner` `OnceLock`)
  - `packages/tddy-host-service/src/ssh_agent.rs` (routing `WellKnownAgentSockets` and `WireProtocolAgentProbe` to `brokered` when supervised and `os_user != daemon_user`, plus `.with_user_runner(...)` test constructors)
  - `packages/tddy-daemon/src/runtime/mount_host.rs` (calling `tddy_host_service::ssh_agent::set_user_runner(...)` at daemon startup)
- **Does NOT own**:
  - `tddy-supervisor` / `tddy-spawn` (`n1`)
  - `host_tooling/subprocess.rs`, `ssh_config.rs`, `tmux.rs` (`n2`)
  - `tddy-git` / `service_util.rs` worktree ops (`n4`)
  - `AddHostKey` privileged write path (remains open TODO)

## Placement

- **Unit**: Stack `#supervised-rpi5` (`3/5`)
- **Base**: `feature/supervised-rpi5/probe-exit-status-and-ssh-config` (`n2`)
- **Branch**: `feature/supervised-rpi5/brokered-agent-probe`
- **Reason**: Depends on `n1` (`OsUserShell` `PATH` + `UserRunOutput.stderr`), flattened into the linear `#supervised-rpi5` stack after Wave 2 sibling `n2` (flattening cost: `n3` merges after `n2`, disjoint files in `tddy-host-service`), and sits below Wave 3 `n4` (`as-user-worktree-ops`) whose SSH fetches rely on `WellKnownAgentSockets`.

## Dependencies

- **Depends on**:
  - `n1` (`feature/supervised-rpi5/relayed-shell-io`) — `OsUserShell` `PATH` + `UserRunOutput.stderr` (behaviour).
  - `n2` (`feature/supervised-rpi5/probe-exit-status-and-ssh-config`) — linear stack base only (no code dependency; disjoint files).
- **Depended on by**:
  - `n4` (`feature/supervised-rpi5/as-user-worktree-ops`) — `git_remote_ssh_env_for(os_user)` calls `WellKnownAgentSockets.socket_for(os_user)` so SSH fetches reach `mantas`'s live agent socket (behaviour).

## Draft PR contract

- New brokered probe surface (`set_user_runner`, `BrokeredAgentSockets`, `parse_brokered_agent_probe`, `WellKnownAgentSockets::with_user_runner`, `WireProtocolAgentProbe::with_user_runner`) compiles and passes clippy (`cargo check -p tddy-host-service -p tddy-daemon --all-targets`, `cargo clippy -p tddy-host-service -p tddy-daemon -- -D warnings`).
- New production bodies carry `// TODO(brokered-agent-probe): implement` markers until `/green`.
- Acceptance and unit tests fail strictly on the missing `brokered-agent-probe` implementation.

## Green wave

- **Wave**: 2 (unmet behaviour dependency is Wave 1 `n1`; 1 dependent `n4` in Wave 3).

## Summary

Brokers `/run/user/<uid>` ssh-agent discovery and key listing through `BackendUserRunner` / `tddy-supervisor` when running as an unprivileged supervised daemon, fixing both `GetHostTooling` (`ssh_agent`) and all 8 `WellKnownAgentSockets` callers (`ClonePlanner`, `SettlingGitKeyGate`, `git_remote_ssh_env_for`, etc.).

## Background

On a default supervised install (`DAEMON_USER=tddy` != `os_user=mantas`), `/run/user/<uid>` is mode `0700`. In-process `DiskFs::metadata` and `UnixStream::connect` always fail with `PermissionDenied`, causing `WellKnownAgentSockets` to return the first candidate (`/run/user/<uid>/ssh-agent.socket`) even when the live agent is `/run/user/<uid>/openssh_agent`, and causing `WireProtocolAgentProbe` to report `Permission denied`.

## Scope

1. Convert `packages/tddy-host-service/src/ssh_agent.rs` to keep existing wire-protocol code intact and add `packages/tddy-host-service/src/ssh_agent/brokered.rs` (keeping `ssh_agent.rs` under length budget):
   - `pub fn set_user_runner(runner: BackendUserRunner)` (process-global `OnceLock`, set once at daemon startup).
   - `pub struct BrokeredAgentProbeResult { pub socket: Option<PathBuf>, pub keys: Vec<AgentKey> }` and pure parser `parse_brokered_agent_probe(stdout: &str) -> Result<BrokeredAgentProbeResult, String>` + script builder `agent_probe_shell_script(candidates: &[PathBuf]) -> String`.
   - When `runner` is present and `os_user` is not the daemon's own user (checked via `EffectiveIdentity::current()`), run `/bin/sh -c <script>` through the runner as `os_user`. The script checks the 5 fixed candidates in priority order (`[ -S "$p" ]`), runs `SSH_AUTH_SOCK="$p" ssh-add -l`, emits sentinel-framed socket path + key lines for the first agent holding keys (or first empty reachable agent if none hold keys), and exits 0.
2. Wire `WellKnownAgentSockets` (via optional injected `Arc<dyn BrokeredUserRunner>` or process-global `USER_RUNNER`) and `WireProtocolAgentProbe` (likewise) to use the brokered probe when supervised and `os_user != daemon_user`, and keep the existing in-process path unchanged when unsupervised or same-user.
3. Call `tddy_host_service::ssh_agent::set_user_runner(...)` in `packages/tddy-daemon/src/runtime/mount_host.rs` when `BackendUserRunner` is constructed.

## Technical Changes

### State A (After `n2`)
- `WellKnownAgentSockets` is a unit struct running `DiskFs::metadata` and `UnixStream::connect` in-process as `tddy`.
- `WireProtocolAgentProbe` opens `UnixStream::connect` in-process as `tddy`.
- `mount_host.rs` wires `user_runner` into `SubprocessHostToolingProbe` and `SpawnedHostUserFiles`, not into `ssh_agent`.

### State B (Target after `/green`)
- `ssh_agent::set_user_runner` registers the daemon's `BackendUserRunner` once at startup in `mount_host.rs`.
- `WellKnownAgentSockets` and `WireProtocolAgentProbe` delegate to `ssh_agent::brokered` whenever supervised and `os_user != daemon_user`, returning the exact live agent socket (e.g. `/run/user/1000/openssh_agent`) and parsed `AgentKey` list without touching `/run/user/<uid>` in-process.
- Same-user and unsupervised hosts keep the direct in-process wire-protocol probe unchanged.

### Delta
- `packages/tddy-host-service/src/ssh_agent.rs`
- `packages/tddy-host-service/src/ssh_agent/brokered.rs` (new)
- `packages/tddy-daemon/src/runtime/mount_host.rs`

## Implementation Milestones

Numbered green steps for `/green`:
1. Implement `agent_probe_shell_script`, `parse_brokered_agent_probe`, and `brokered_probe_as_user` in `packages/tddy-host-service/src/ssh_agent/brokered.rs`.
2. Wire `WellKnownAgentSockets::socket_for` and `WireProtocolAgentProbe::probe` in `packages/tddy-host-service/src/ssh_agent.rs` to route cross-user supervised calls through `brokered_probe_as_user` (checking injected runner first, then process-global `USER_RUNNER`), keeping same-user / unsupervised direct probing untouched.
3. Wire `tddy_host_service::ssh_agent::set_user_runner` in `packages/tddy-daemon/src/runtime/mount_host.rs`.
4. Run scoped verification: `./test -p tddy-host-service -p tddy-daemon` and `cargo clippy -p tddy-host-service -p tddy-daemon -- -D warnings`.

## Testing Plan

- **Acceptance tests** (`packages/tddy-host-service/tests/brokered_agent_probe.rs`):
  - Using a fake `BrokeredUserRunner` representing a supervised cross-user host where `/run/user/<uid>/ssh-agent.socket` is absent and `/run/user/<uid>/openssh_agent` holds an ed25519 key: `WellKnownAgentSockets` returns `Ok(Some("/run/user/<uid>/openssh_agent"))` and `WireProtocolAgentProbe` returns `Ok(AgentProbe::Reachable([key]))`.
  - When a first candidate (`gpg-agent`) answers empty and a later candidate (`openssh_agent`) holds a key, the key-holding socket wins.
  - When an agent answers with no identities, `socket_for` returns `Ok(Some(socket))` and `probe` returns `Ok(AgentProbe::Reachable([]))`.
  - When no candidate socket exists, `socket_for` returns `Ok(None)` and `probe` returns `Ok(AgentProbe::NoAgent)`.
  - When the brokered runner fails (refusal / unreachable supervisor), both return `Err(...)` rather than `NoAgent`.
- **Unit tests** (`packages/tddy-host-service/src/ssh_agent/brokered.rs`):
  - `parse_brokered_agent_probe` parses `SHA256:` fingerprints, key types, comments (including spaces), empty agent, no agent, and rejects malformed output.
  - `agent_probe_shell_script` includes all 5 fixed candidates in priority order and quotes paths safely.

## Acceptance Tests

Auto-approved by operator (2026-12-15) and verified failing on missing `brokered-agent-probe` implementation:
1. `packages/tddy-host-service/tests/brokered_agent_probe.rs:62` — `brokered_agent_probe_selects_key_holding_openssh_agent_over_absent_first_candidate` (fails: `brokered ssh-agent probe not implemented`)
2. `packages/tddy-host-service/tests/brokered_agent_probe.rs:95` — `brokered_agent_probe_reports_empty_reachable_agent_distinct_from_no_agent` (fails: `brokered ssh-agent probe not implemented`)
3. `packages/tddy-host-service/tests/brokered_agent_probe.rs:117` — `brokered_agent_probe_reports_no_agent_when_no_candidate_socket_exists` (fails: `brokered ssh-agent probe not implemented`)
4. `packages/tddy-host-service/tests/brokered_agent_probe.rs:135` — `brokered_agent_probe_surfaces_broker_refusal_instead_of_fabricating_no_agent` (fails: `expected refusal reason, got: brokered ssh-agent probe not implemented`)

## TODO

- [x] Discovery complete and persisted
- [x] Scope & API boundaries defined
- [x] Deferred-work & code-issues cross-check completed
- [x] PRD drafted
- [x] Owned API surface published (Pass 2 step 6d)
- [x] Acceptance tests written, reviewed by operator, and confirmed failing (Pass 2 step 6e)
- [x] Unit/integration tests written and confirmed failing (Pass 2 step 6f)
- [ ] Implementation complete and scoped tests green (`/green`)
- [ ] Validation & PR wrap (`/pr-wrap`)
