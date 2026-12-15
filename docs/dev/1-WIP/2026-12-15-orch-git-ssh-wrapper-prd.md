# Local & Orchestrated Sessions Settle SSH Keys Through `tddy-tools git-ssh` - PRD

**Date**: 2026-12-15
**PRD Type**: Bug Fix

## Affected Features

- **Primary Feature**: [Cloning over SSH: the key is loaded into the agent before the clone](../../ft/daemon/clone-ssh-passphrase.md) — `An agent's own git` extends from managed toolcall-socket sessions to all local unmanaged CLI sessions (including orchestrated workers) and delivers the settled `SSH_AUTH_SOCK` to `tddy-tools git-ssh`.
- **Related Feature 1**: [A target session's git key](../../ft/daemon/target-session-ssh-key.md) — `SettleOwnSshKey` serves both local daemon-host sessions and target sessions, and the target `tddy-tools` shim delegates `git-ssh` to the target's installed `tddy-tools` binary instead of rejecting it.

## Summary

Orchestrated workers and plain local CLI sessions launched with `GIT_SSH_COMMAND="tddy-tools git-ssh"` currently fail on every SSH git operation (`git fetch`, `git pull`, `git push`, `git ls-remote`). This change fixes all five defects along that path: recording `owner_subject` on local starts/resumes/child spawns, settling local sessions in `OwnSessionSshKeys` via `SessionSshKeyHandler`, giving all CLI agents (including those without `Capability::OperatorNotify`) a `hook_token` and own-session pointer credentials while dropping the `OperatorNotify` gate on `SettleOwnSshKey`, returning the settled `agent_socket` so `tddy-tools git-ssh` sets `SSH_AUTH_SOCK` before `exec ssh -o BatchMode=yes`, and delegating `git-ssh` in the target `tddy-tools` shim to the next `tddy-tools` binary on `PATH`.

## Background

Live reproduction in orchestrated session `01a2783d-7608-7231-a060-e3df58c1a3af` (`antigravity-cli`, local daemon host, `TDDY_SOCKET` unset, `SSH_AUTH_SOCK` unset):

```
$ git ls-remote git@github.com:uppin/tddy-coder.git HEAD
tddy: git-ssh: session 01a2783d-7608-7231-a060-e3df58c1a3af records no owner to ask about its SSH key
fatal: Could not read from remote repository.  (exit 128)
```

Earlier orchestrated workers (`codex-cli`, `opencode-cli`, etc.) also failed with missing `TDDY_HOOK_TOKEN` because non-`OperatorNotify` agents were never given a `hook_token` or `.tddy/session.json` own-session credentials, and workers had to fall back to HTTPS + `gh` tokens. On supervised/systemd daemons where `SSH_AUTH_SOCK` is unset in spawned agent environments, `tddy-tools git-ssh` also had no way to reach the settled `ssh-agent` socket.

## Proposed Changes

### What's Changing

1. **Always record `owner_subject` for CLI sessions** (`tddy-agent-launch`):
   - `start_cli_harness_session` records `owner_subject: (!subject.is_empty()).then(|| subject.clone())` for local and target sessions alike.
   - `resume_cli_harness` backfills a missing `owner_subject` from the resume caller for local sessions as well as target sessions.
   - `start_spawned_cli_child` (`GrillMeConversationSpawnHandler::spawn_conversation`) resolves and passes the owner subject from `child.account_access` instead of `String::new()`.

2. **Settle both local and target sessions in `OwnSessionSshKeys`** (`tddy-agent-launch`):
   - When `metadata.target.is_none()`, `OwnSessionSshKeys::settle` resolves `os_user`'s agent socket via `WellKnownAgentSockets`, builds a `SessionSshKeyHandler` with `self.launch.spawn_backend` and `self.launch.the_daemon_host_key_loading()`, and settles on the daemon host (asking `owner` with `PromptWait::MidSession` and `KeyOperation::AgentGit`).
   - When `metadata.target.is_some()`, existing target settlement via `TargetSshKeyHandler` is unchanged.

3. **Give every CLI agent own-session credentials for `SettleOwnSshKey` and remove the `OperatorNotify` gate** (`tddy-agent-launch`, `tddy-session-activity`):
   - Every CLI launch (`wire_session_agent` and `resumed_session_wiring`) mints/reuses a `hook_token` and populates the own-session daemon coordinates (`notify_env_pairs`: `TDDY_SESSION_ID`, `TDDY_OS_USER`, `TDDY_HOOK_TOKEN`, `TDDY_DAEMON_SOCKET`/`TDDY_DAEMON_URL`) in `.tddy/session.json`, even when the agent spec does not declare `Capability::OperatorNotify` (e.g., `codex-cli`, `opencode-cli`, `muse-cli`, `warp-cli`, `oz-cli`).
   - The `agent-system-prompt.md` operator-notify guidance stays gated on `Capability::OperatorNotify` and `role.name.is_empty()`.
   - `ActivityServiceImpl::settle_own_ssh_key_impl` authenticates any agent session that recorded a `hook_token` (using constant-time `hook_token_matches`) without requiring `Capability::OperatorNotify`. `ReportOperatorNotification` and `RenameOwnSession` keep their `Capability::OperatorNotify` gate.

4. **Carry the settled `agent_socket` from daemon-host settlement to `tddy-tools git-ssh`** (`tddy-service`, `tddy-toolcall`, `tddy-agent-launch`, `tddy-session-activity`, `tddy-tools`):
   - `activity.proto`: `SettleOwnSshKeyResponse` gains `string agent_socket = 3;` (empty when no daemon-host agent socket was needed/used, e.g. passphraseless key or target session whose `SSH_AUTH_SOCK` is already pinned).
   - `tddy-toolcall`: `SshKeyResponse::Ready { agent_socket: Option<String> }` (serialized with `#[serde(default, skip_serializing_if = "Option::is_none")]` for wire compatibility).
   - `SessionSshKeyHandler` extracts `agent` from `GitKey::InAgent { agent, .. }` / `GitKey::AgentIdentity { agent }` and returns `SshKeyResponse::Ready { agent_socket: Some(agent) }` (and `None` for `NoPassphrase` / `NotOverSsh` / `ForwardedAgent`). `TargetSshKeyHandler` returns `agent_socket: None`.
   - `tddy-tools git-ssh::exec_ssh` sets `SSH_AUTH_SOCK` on the `ssh` command when the `Ready` response carries a non-empty `agent_socket`.

5. **Target `tddy-tools` shim delegates `git-ssh`** (`tddy-host-roster`):
   - `shim_script.sh` adds a `git-ssh` branch that locates the next executable `tddy-tools` on `PATH` (skipping the shim's own directory) and `exec`s it with `git-ssh "$@"`. If none is installed on the target, it fails readably on stderr naming that `tddy-tools` is not installed on the target. Unsupported subcommands (e.g. `frobnicate`) keep their existing refusal.

### What's Staying the Same

- No passphrase, askpass helper, or answerable prompt token ever reaches any agent process tree.
- `ssh` still runs with `-o BatchMode=yes` and never prompts interactively.
- `ReportOperatorNotification` and `RenameOwnSession` remain gated on `Capability::OperatorNotify`.
- `tddy-remote-git-repo` (LiveKit facilitator transport) is untouched.
- Target sessions' pinned `~/.ssh/tddy-agent.sock` and forwarded-agent behavior are unchanged.

## Impact Analysis

### Technical Impact

- Proto addition (`SettleOwnSshKeyResponse.agent_socket = 3`) in `packages/tddy-service/proto/activity.proto` plus regenerated TS bindings in `packages/tddy-client-web` and `packages/tddy-rust-typescript-tests`.
- `SshKeyResponse::Ready` gains `agent_socket: Option<String>` across `tddy-toolcall`, `tddy-agent-launch`, `tddy-session-activity`, `tddy-tools`.
- `tddy-host-roster` bash shim script adds `git-ssh` delegation.

### User Impact

- Orchestrated workers and plain local CLI sessions (`claude-cli`, `cursor-cli`, `antigravity-cli`, `codex-cli`, `opencode-cli`, `muse-cli`, `warp-cli`, `oz-cli`) can fetch and push over SSH through `tddy-tools git-ssh` without falling back to HTTPS or manually exporting `SSH_AUTH_SOCK`.
- A locked key prompts the session's owner in their inbox for 10 minutes (`AgentGit`) and completes the git command once answered.

## Implementation Plan

1. Add `agent_socket` to `activity.proto` (and regenerate TS) and `SshKeyResponse::Ready`.
2. Wire `SessionSshKeyHandler` and `OwnSessionSshKeys` (`TargetSessionsSshKeys` → local + target dispatch).
3. Record `owner_subject` on local CLI start, resume, and spawned child; mint `hook_token` + own-session pointer credentials for all CLI agents; drop the `OperatorNotify` gate in `settle_own_ssh_key_impl`.
4. Pass returned `agent_socket` as `SSH_AUTH_SOCK` in `tddy-tools git-ssh::exec_ssh`.
5. Delegate `git-ssh` in `tddy-host-roster/src/shim_script.sh`.

## Acceptance Criteria

- [ ] A local CLI session (including an orchestrated worker without `TDDY_SOCKET` and without `SSH_AUTH_SOCK`) records `owner_subject` at start, settles its SSH key through `SettleOwnSshKey` on the daemon host (prompting its owner mid-session when locked), receives the settled `agent_socket`, and completes `git clone` / `git fetch` / `git push` over SSH.
- [ ] A resumed local CLI session without a recorded `owner_subject` backfills `owner_subject` from its caller, and a child spawned via `start_spawned_cli_child` records its owner's subject.
- [ ] A CLI agent without `Capability::OperatorNotify` (e.g. `codex-cli`) receives a `hook_token` and own-session credentials in `.tddy/session.json` on start and resume, and `SettleOwnSshKey` authenticates it via `hook_token` (while still refusing wrong/missing hook tokens).
- [ ] `tddy-tools git-ssh` sets `SSH_AUTH_SOCK` from the `Ready` response's `agent_socket` when present before execing `ssh -o BatchMode=yes` (and leaves `SSH_AUTH_SOCK` untouched when absent).
- [ ] The target `tddy-tools` shim delegates `git-ssh` to the next `tddy-tools` binary on `PATH` (skipping itself) and exits non-zero readably when no binary is installed on the target; unsupported subcommands keep failing as before.

## References

- [Cloning over SSH](../../ft/daemon/clone-ssh-passphrase.md)
- [A target session's git key](../../ft/daemon/target-session-ssh-key.md)
- Changeset: [2026-12-15-orch-git-ssh-wrapper.md](./2026-12-15-orch-git-ssh-wrapper.md)
