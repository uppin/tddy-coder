# Changeset: Local & Orchestrated Sessions Settle SSH Keys Through `tddy-tools git-ssh`

**Date**: 2026-12-15
**Status**: 🚧 In Progress
**Type**: Bug Fix
**PR**: [#1243](https://github.com/uppin/tddy-coder/pull/1243)
**Complexity**: 4 — multi-crate change (`tddy-service`, `tddy-toolcall`, `tddy-session-activity`, `tddy-agent-launch`, `tddy-session-lifecycle`, `tddy-tools`, `tddy-host-roster`), proto contract addition (`SettleOwnSshKeyResponse.agent_socket`), real `sshd`/`ssh-agent`/bash-shim integration tests
**Snapshot mode:** full

## Initial Discovery

Full codebase exploration that grounded this plan: [initial-discovery.md](./2026-12-15-orch-git-ssh-wrapper-initial-discovery.md).

State A below is distilled from that file. Do not duplicate grep traces or file dumps here.

## Responsibility

Make `GIT_SSH_COMMAND="tddy-tools git-ssh"` work end-to-end for orchestrated workers and all unmanaged local CLI sessions (and target sessions running under the host-launch `tddy-tools` shim):
- Record `owner_subject` on local CLI start, resume, and `start_spawned_cli_child`.
- Handle local daemon-host sessions (`metadata.target.is_none()`) in `OwnSessionSshKeys` (`TargetSessionsSshKeys::settle`) via `SessionSshKeyHandler`.
- Mint `hook_token` and write own-session daemon coordinates into `.tddy/session.json` for all CLI agents (regardless of `Capability::OperatorNotify`), and remove the `Capability::OperatorNotify` gate from `SettleOwnSshKey`.
- Carry optional `agent_socket` on `SshKeyResponse::Ready` and `SettleOwnSshKeyResponse`, and apply it as `SSH_AUTH_SOCK` in `tddy-tools git-ssh::exec_ssh`.
- Delegate `git-ssh` in `packages/tddy-host-roster/src/shim_script.sh` to the next `tddy-tools` binary on `PATH`.

## Boundaries

This PR explicitly does **not**:
- Renew short-lived CLI session tokens (`TDDY_REMOTE_SESSION_TOKEN`) past 24 h — that is owned by `n2` (`feature/orch-git-ssh/cli-token-renewal`).
- Modify `tddy-remote-git-repo` (LiveKit facilitator git transport).
- Remove the `Capability::OperatorNotify` gate on `ReportOperatorNotification` or `RenameOwnSession`, or add notify system-prompt guidance to non-`OperatorNotify` agents.
- Split `opencode_cli_spawn/resume.rs` (recorded unclaimed oversized file; edits there stay minimal).
- Note on shared files with standalone sibling `n2`: both nodes edit `cli_agent_steps.rs`, `resumed_wiring.rs`, `opencode_cli_spawn.rs`, and `opencode_cli_spawn/resume.rs` on disjoint lines (whichever merges second rebases trivially).

## Placement

**Streak:** `#orch-git-ssh` — n1 of 2
**Unit:** standalone
**Base:** `master`
**Snapshot mode:** full — the worktree builds Rust and proto codegen normally
**Why standalone:** depends on no other node of the streak, and `n2` depends on nothing here.

## Dependencies

None — standalone PR based on `master`.

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| — | — | — | — |

## Draft PR contract

First push (commit 2, after docs commit 1) publishes:
- Proto addition (`SettleOwnSshKeyResponse.agent_socket = 3`) + regenerated TS files.
- Updated public enum variant `SshKeyResponse::Ready { agent_socket: Option<String> }` (`tddy-toolcall`) and `SessionAccountAccess::subject(&self) -> Option<String>` (`tddy-agent-launch`), compiling cleanly across touched crates with `// TODO(n1): implement` on unimplemented production behaviors.
- Failing acceptance tests and unit/integration tests pinning all five defects (verified failing for missing n1 implementation, not compile errors or unrelated failures).

## Green wave

**Wave:** 1 of 1
**Greenable independently:** yes — standalone PR on `master`, all tests exercise only n1's own surface and real local `sshd`/`ssh-agent`/bash fixtures.
**Concurrent with:** n2 (`feature/orch-git-ssh/cli-token-renewal`, PR number added in pass 2)
**Blocks:** none

The streak's real dependency edges:

    (n1, n2: standalone)

## Prerequisites

Open items in `packages/*/docs/code-issues/` and [`docs/dev/todo/`](../todo/) this change runs into:

| Item | Verdict | What this change does about it |
|---|---|---|
| `packages/tddy-agent-launch/docs/code-issues/oversized-file-opencode-cli-spawn-resume.md` (541 lines, unclaimed) | ⚠ **During** | Recorded, not split here (no file splits outside sweep PRs). Keep our change in `resume.rs` to editing the existing `owner_subject` backfill condition (net 0 lines added). |
| `packages/tddy-agent-launch/docs/code-issues/complexity-cli-agent-steps-wire-session-agent.md` (unclaimed) | ⚠ **During** | Recorded, not split here. Extract any new own-session pointer/hook-token logic into a small dedicated helper function in `cli_agent_steps.rs` so `wire_session_agent` complexity does not grow. |
| `packages/tddy-agent-launch/docs/code-issues/complexity-cli-agent-steps-resumed-wiring-resumed-session-wiring.md` (unclaimed) | ⚠ **During** | Recorded, not split here. Route resumed non-`OperatorNotify` own-session pointer wiring through a small helper. |
| [`2026-12-10-agent-git-key-grew-two-over-budget-files.md`](../todo/2026-12-10-agent-git-key-grew-two-over-budget-files.md) | ⚠ **During** | Recorded, not fixed here (`tddy-toolcall/src/toolcall/listener.rs` is not grown by this change; only `ssh_key.rs` changes). |

Note: `packages/tddy-tools-cli` and `packages/tddy-core` have no `docs/code-issues/` directory (not yet analyzed).

## Affected Packages

- **tddy-service**: [README.md](../../packages/tddy-service/README.md) — `SettleOwnSshKeyResponse.agent_socket = 3` in `proto/activity.proto`
- **tddy-client-web**: [README.md](../../packages/tddy-client-web/README.md) — regenerated `src/gen/activity_pb.ts`
- **tddy-rust-typescript-tests**: generated `gen/activity_pb.ts`
- **tddy-toolcall**: [README.md](../../packages/tddy-toolcall/README.md) — `SshKeyResponse::Ready { agent_socket: Option<String> }`
- **tddy-session-activity**: [README.md](../../packages/tddy-session-activity/README.md) — drop `Capability::OperatorNotify` gate in `settle_own_ssh_key_impl` and pass `agent_socket` through
- **tddy-agent-launch**: [README.md](../../packages/tddy-agent-launch/README.md) — `owner_subject` on local start/resume/child, local settlement in `OwnSessionSshKeys`, `agent_socket` from `SessionSshKeyHandler`, `hook_token` + own-session pointer credentials for all CLI agents
- **tddy-tools**: [README.md](../../packages/tddy-tools/README.md) — `git_ssh.rs` propagates `agent_socket` into `SSH_AUTH_SOCK` on `exec_ssh`
- **tddy-tools-cli**: CLI integration tests for `git-ssh` passing `SSH_AUTH_SOCK`
- **tddy-host-roster**: [README.md](../../packages/tddy-host-roster/README.md) — `shim_script.sh` delegates `git-ssh` to next `tddy-tools` on `PATH`

## Related Feature Documentation

- [PRD: Local & Orchestrated Sessions Settle SSH Keys Through `tddy-tools git-ssh`](./2026-12-15-orch-git-ssh-wrapper-prd.md)
- [Cloning over SSH](../../ft/daemon/clone-ssh-passphrase.md)
- [A target session's git key](../../ft/daemon/target-session-ssh-key.md)

## Summary

Fixes five compounding defects so orchestrated workers and all local CLI sessions can fetch and push over SSH through `GIT_SSH_COMMAND="tddy-tools git-ssh"`, including agents without `Capability::OperatorNotify`, hosts without inherited `SSH_AUTH_SOCK`, and target sessions using the host-launch `tddy-tools` shim.

## Background

See [PRD](./2026-12-15-orch-git-ssh-wrapper-prd.md) and [initial-discovery.md](./2026-12-15-orch-git-ssh-wrapper-initial-discovery.md).

## Scope

- [ ] **Package Documentation**: Update package docs and feature docs on wrap
- [ ] **Implementation**: Complete all 5 fixes across the affected crates
- [ ] **Testing**: All acceptance and unit/integration tests passing
- [ ] **Integration**: Scoped package test suites and proto codegen check passing
- [ ] **Technical Debt**: Production readiness gaps addressed
- [ ] **Code Quality**: Scoped clippy (`-D warnings`), `cargo fmt`, and code review complete

## Technical Changes

### State A (Current)

- `opencode_cli_spawn.rs:455` sets `owner_subject: target.as_ref().map(|_| subject.clone())`; `resume.rs:74` only backfills when `metadata.target.is_some()`; `cli_branch_starts.rs:415` passes `subject: String::new()`.
- `TargetSessionsSshKeys::settle` (`target_ssh_key.rs:77-139`) unconditionally calls `self.launch.tab_target_shell().target_of(&session_dir, owner)` and fails for any local session (`metadata.target.is_none()`).
- `cli_agent_steps.rs:146,183` and `resumed_wiring.rs:109` only mint `hook_token` and populate `.tddy/session.json`'s `notify` map for `Capability::OperatorNotify` agents; `settle_own_ssh_key_impl` (`own_session_ssh_key.rs:48`) rejects any session type without `Capability::OperatorNotify`.
- `SessionSshKeyHandler::ssh_key` discards `GitKey`'s `agent` socket path (`Ok(_) => SshKeyResponse::Ready`); `SettleOwnSshKeyResponse` has no `agent_socket` field; `tddy-tools git-ssh::exec_ssh` never sets `SSH_AUTH_SOCK`.
- `tddy-host-roster/src/shim_script.sh` rejects `git-ssh` with `'git-ssh' is not available on a target`, shadowing any real `tddy-tools` binary on the target's `PATH`.

### State B (Target)

- Local and target CLI sessions record `owner_subject` on start, resume (backfill when absent), and `start_spawned_cli_child`.
- `OwnSessionSshKeys::settle` checks `metadata.target`:
  - `None` (local daemon host): resolves `os_user`'s agent socket via `WellKnownAgentSockets` and delegates to `SessionSshKeyHandler` with `self.launch.spawn_backend`, `self.launch.askpass`, and `self.launch.the_daemon_host_key_loading()`.
  - `Some(_)` (target): resolves `tab_target_shell().target_of(...)` and delegates to `TargetSshKeyHandler` as before.
- Every CLI start and resume mints/reuses a `hook_token` and writes the own-session daemon coordinates (`notify_env_pairs`) into `.tddy/session.json` (only writing `agent-system-prompt.md` when `Capability::OperatorNotify` and `role.name.is_empty()`). `SettleOwnSshKey` authenticates via `hook_token_matches(meta.hook_token.as_deref(), &req.hook_token)` for any session type without gating on `Capability::OperatorNotify`.
- `SshKeyResponse::Ready { agent_socket: Option<String> }` and `SettleOwnSshKeyResponse.agent_socket` carry the verified daemon-host agent socket (`GitKey::InAgent { agent, .. }` / `GitKey::AgentIdentity { agent }`). `tddy-tools git-ssh::exec_ssh` sets `SSH_AUTH_SOCK` on the `ssh` command when `agent_socket` is `Some(non_empty)`.
- `shim_script.sh` handles `git-ssh` by searching `PATH` for the next executable `tddy-tools` (skipping the shim's own directory) and `exec`ing it with `git-ssh "$@"`, failing readably when none is found.

### Delta (What's Changing)

#### `tddy-service` (+ `tddy-client-web`, `tddy-rust-typescript-tests`)
- `proto/activity.proto`: add `string agent_socket = 3;` to `SettleOwnSshKeyResponse`. Regenerate TS with `scripts/generated-code.sh write`.

#### `tddy-toolcall`
- `src/toolcall/ssh_key.rs`: change `SshKeyResponse::Ready` to `SshKeyResponse::Ready { #[serde(default, skip_serializing_if = "Option::is_none")] agent_socket: Option<String> }` (with helper `SshKeyResponse::ready()` / `SshKeyResponse::ready_with_agent(socket)` if helpful).

#### `tddy-session-activity`
- `src/service/own_session_ssh_key.rs`: remove the `Capability::OperatorNotify` check in `settle_own_ssh_key_impl`; map `SshKeyResponse::Ready { agent_socket }` into `SettleOwnSshKeyResponse { outcome: Ready, reason: String::new(), agent_socket: agent_socket.unwrap_or_default() }`.

#### `tddy-agent-launch`
- `src/session_acting_identity.rs`: add `pub fn subject(&self) -> Option<String>` on `SessionAccountAccess`.
- `src/session_ssh_key.rs`: map `Ok(GitKey::InAgent { agent, .. } | GitKey::AgentIdentity { agent })` → `SshKeyResponse::Ready { agent_socket: Some(agent) }` and other `Ok(_)` → `SshKeyResponse::Ready { agent_socket: None }`.
- `src/target_ssh_key.rs`: branch on `metadata.target.is_none()` in `TargetSessionsSshKeys::settle` to settle locally with `SessionSshKeyHandler` (resolving `WellKnownAgentSockets.socket_for(os_user)`), keeping target handling for `metadata.target.is_some()`.
- `src/opencode_cli_spawn.rs`: set `owner_subject: (!subject.is_empty()).then(|| subject.clone())`.
- `src/opencode_cli_spawn/resume.rs`: backfill `owner_subject` whenever empty and `!caller.trim().is_empty()` (drop `metadata.target.is_some() &&`).
- `src/cli_branch_starts.rs`: pass `subject: child.account_access.subject().unwrap_or_default()`.
- `src/cli_agent_steps.rs` & `src/cli_agent_steps/resumed_wiring.rs`: always mint/carry `hook_token` for CLI starts (keeping `record_hook_answer_wait` / hook rendering gated on `Capability::Hooks`) and always populate `notify_env` pairs for `.tddy/session.json` on ordinary sessions (keeping `agent-system-prompt.md` gated on `Capability::OperatorNotify`).

#### `tddy-tools` (+ `tddy-tools-cli`)
- `src/git_ssh.rs`: thread `agent_socket` from `SettleOwnSshKeyResponse` and `SshKeyResponse::Ready { agent_socket }` into `exec_ssh(&args.args, agent_socket.as_deref())`, setting `command.env("SSH_AUTH_SOCK", socket)` when `Some(socket)` and non-empty.

#### `tddy-host-roster`
- `src/shim_script.sh`: add `git-ssh)` case that finds the next executable `tddy-tools` in `PATH` excluding the shim's own dir and `exec`s `"$real_bin" git-ssh "$@"`; fails readably on stderr if none is found.

## Implementation Milestones (Numbered Green Steps)

1. **Green step 1 — `SshKeyResponse::Ready` + proto `agent_socket` (`tddy-toolcall`, `tddy-service`, `tddy-session-activity`)**:
   - Complete `SessionSshKeyHandler` returning `agent_socket` from `GitKey` (`InAgent`/`AgentIdentity`), pass `agent_socket` through `settle_own_ssh_key_impl`, and remove the `Capability::OperatorNotify` gate from `settle_own_ssh_key_impl`.
   - Verify `./test -p tddy-toolcall -p tddy-service -p tddy-session-activity`.
2. **Green step 2 — Local settlement in `OwnSessionSshKeys` + `owner_subject` on start/resume/child (`tddy-agent-launch`)**:
   - Implement `SessionAccountAccess::subject()`.
   - Record `owner_subject` on local start (`opencode_cli_spawn.rs`), local resume (`resume.rs`), and `start_spawned_cli_child` (`cli_branch_starts.rs`).
   - Dispatch `metadata.target.is_none()` in `TargetSessionsSshKeys::settle` to `SessionSshKeyHandler` on the daemon host (with `WellKnownAgentSockets`).
3. **Green step 3 — `hook_token` + `.tddy/session.json` own-session coordinates for all CLI agents (`tddy-agent-launch`)**:
   - Mint `hook_token` and populate `notify_env` pairs in `.tddy/session.json` for non-`OperatorNotify` CLI agents on start (`cli_agent_steps.rs`) and resume (`resumed_wiring.rs`), while preserving `Capability::OperatorNotify` gating for `agent-system-prompt.md`.
   - Verify `./test -p tddy-agent-launch`.
4. **Green step 4 — `SSH_AUTH_SOCK` propagation in `tddy-tools git-ssh` (`tddy-tools`, `tddy-tools-cli`)**:
   - Pass `agent_socket` from `SshKeyResponse::Ready` / `SettleOwnSshKeyResponse` into `exec_ssh`, setting `SSH_AUTH_SOCK` when non-empty.
   - Verify `./test -p tddy-tools -p tddy-tools-cli`.
5. **Green step 5 — Target shim `git-ssh` delegation (`tddy-host-roster`)**:
   - Implement `git-ssh)` delegation in `shim_script.sh` skipping the shim's own directory on `PATH`.
   - Verify `./test -p tddy-host-roster`.
6. **Green step 6 — Verification & lint**:
   - Run scoped `cargo clippy` (`-D warnings`), `cargo fmt --all --check`, `scripts/generated-code.sh check`, and scoped `./test -p ...` for all touched packages.

## Testing Plan

### Testing Strategy

- **Integration / acceptance tests** across real seams:
  - Real `ActivityServiceImpl::settle_own_ssh_key` for non-`OperatorNotify` sessions (`codex-cli`) and `agent_socket` propagation (`tddy-session-activity`).
  - Real `sshd` + `ssh-agent` + `tddy-askpass` + `OwnSessionSshKeys` (`TargetSessionsSshKeys`) settling a local session (`metadata.target = None`) whose `SSH_AUTH_SOCK` is unset (`tddy-agent-launch`).
  - Real `wire_session_agent` + `resumed_session_wiring` verifying `codex-cli` receives `hook_token` + `.tddy/session.json` own-session credentials, and real `SessionMetadata` recording `owner_subject` for local sessions (`tddy-agent-launch`).
  - Real `tddy-tools git-ssh` binary against fake daemon & fake `ssh` confirming `SSH_AUTH_SOCK` is exported to `ssh` when `SettleOwnSshKeyResponse.agent_socket` is returned and omitted when empty (`tddy-tools-cli`).
  - Real bash execution of `tddy_tools_shim` delegating `git-ssh` to the next `tddy-tools` on `PATH` and refusing cleanly when none exists (`tddy-host-roster`).

### Coverage Requirements

- [ ] Happy path: local unmanaged session (including orchestrated worker without `TDDY_SOCKET` or `SSH_AUTH_SOCK`) settles locked key on daemon host and runs `ssh` with settled `SSH_AUTH_SOCK`.
- [ ] Non-`OperatorNotify` agent (`codex-cli`): gets `hook_token` + `.tddy/session.json` own-session env, accepted by `SettleOwnSshKey`.
- [ ] Error scenarios: missing/wrong `hook_token` refused; missing `owner_subject` refused; target shim with no real `tddy-tools` on `PATH` fails readably; passphraseless key returns `agent_socket: None`.
- [ ] Edge cases: target session still routes to `TargetSshKeyHandler` with empty `agent_socket`; `git-ssh -G` probe still skips settlement; `start_spawned_cli_child` propagates owner subject.

## Acceptance Tests

### `tddy-session-activity`
- [ ] **Integration**: `a_non_operator_notify_agent_settles_its_own_sessions_key_with_its_hook_token` (`packages/tddy-session-activity/tests/own_session_ssh_key_acceptance.rs`)
- [ ] **Integration**: `a_ready_answer_carries_the_settled_agent_socket_back_to_the_wrapper` (`packages/tddy-session-activity/tests/own_session_ssh_key_acceptance.rs`)

### `tddy-agent-launch`
- [ ] **Acceptance**: `a_local_sessions_own_ssh_key_settles_on_the_daemon_host_and_returns_the_agent_socket` (`packages/tddy-agent-launch/tests/local_own_session_ssh_key.rs`)
- [ ] **Acceptance**: `the_owner_is_asked_for_ten_minutes_with_the_session_and_agent_git_context` & `a_usable_key_goes_straight_to_ssh_without_a_prompt` asserting `ready_with_agent` (`packages/tddy-agent-launch/tests/agent_git_ssh_acceptance.rs`)
- [ ] **Unit**: `a_codex_session_gets_a_hook_token_and_own_session_pointer_without_notify_prompt` (`packages/tddy-agent-launch/src/cli_agent_steps/cli_agent_steps_tests.rs`)
- [ ] **Unit**: `session_account_access_exposes_its_owners_subject` (`packages/tddy-agent-launch/src/session_acting_identity.rs`)

### `tddy-session-lifecycle`
- [ ] **Acceptance**: `a_local_cli_session_records_its_callers_owner_subject_in_session_metadata` (`packages/tddy-session-lifecycle/tests/local_session_owner_subject.rs`)
- [ ] **Acceptance**: `a_resumed_local_cli_session_without_an_owner_backfills_owner_subject_from_its_caller` (`packages/tddy-session-lifecycle/tests/local_session_owner_subject.rs`)

### `tddy-tools-cli`
- [ ] **Acceptance**: `git_ssh_over_daemon_exports_the_settled_agent_socket_to_ssh` (`packages/tddy-tools-cli/tests/git_ssh_over_daemon_cli.rs`)

### `tddy-host-roster`
- [ ] **Acceptance**: `git_ssh_delegates_to_the_next_tddy_tools_on_path` (`packages/tddy-host-roster/tests/host_launch_tools_shim_acceptance.rs`)
- [ ] **Acceptance**: `git_ssh_fails_readably_when_no_tddy_tools_binary_is_installed_on_the_target` (`packages/tddy-host-roster/tests/host_launch_tools_shim_acceptance.rs`)

## Technical Debt & Production Readiness

*(Populated during development)*

## Decisions & Trade-offs

- **Deliver `SSH_AUTH_SOCK` via `SettleOwnSshKeyResponse.agent_socket` / `SshKeyResponse::Ready { agent_socket }` (operator-approved 2026-12-15)**: guarantees `ssh` connects to the exact agent socket the daemon verified/loaded into (`GitKey::InAgent` / `GitKey::AgentIdentity`), handles mid-session agent restarts without stale launch-time env vars, and leaves target sessions' pinned `SSH_AUTH_SOCK` untouched (`agent_socket` empty).
- **Split from CLI token renewal (`n2`)**: zero code or behavioral dependency between git-ssh settlement and 24 h CLI session token renewal, so both ship as independent Wave 1 standalone PRs on `master`.
- **Keep `OperatorNotify` gate on `notify` / `rename-session` only**: `SettleOwnSshKey` is needed by every CLI agent that runs git, so decoupling it from `OperatorNotify` avoids granting `notify`/`rename-session` prompt guidance to agents that don't support it.

## Refactoring Needed

### From @ft-dev (Acceptance Test Creation)
### From @red (TDD Red Phase)
### From @validate-changes (Change Validation)
### From @validate-tests (Test Quality)
### From @prod-ready (Production Readiness)
### From @analyze-clean-code (Code Quality)
### From @refactor (Completed Refactorings)

## Validation Results

*(Populated during validation)*

## TODO

- [x] Record initial discovery (`2026-12-15-orch-git-ssh-wrapper-initial-discovery.md`)
- [x] Cross-check `packages/*/docs/code-issues/` and `docs/dev/todo/` for items this change touches (Step 2b)
- [x] Create/update PRD documentation
- [x] Create changeset (this document)
- [x] Create failing acceptance tests
- [x] Run acceptance tests (verify they fail)
- [x] USER REVIEW — acceptance tests (auto-approved by operator on 2026-12-15)
- [x] TDD Red — write failing unit/integration tests
- [ ] TDD Green — implement with quality code
- [ ] Update documentation with progress
- [ ] Repeat Red→Green→Update cycle until feature complete
- [ ] Run the touched packages' tests (`./test -p ...` per package) — verify 100% pass
- [ ] Validate changes (/validate-changes)
- [ ] Refactor issues from change validation
- [ ] USER REVIEW — development complete
- [ ] Validate tests (/validate-tests)
- [ ] Refactor test issues
- [ ] Validate production readiness (/validate-prod-ready)
- [ ] Refactor production readiness issues
- [ ] Analyze code quality (/analyze-clean-code)
- [ ] Refactor code quality issues
- [ ] Final validation (/validate-changes)
- [ ] Linting and formatting (`cargo clippy -p ... -- -D warnings`, `cargo fmt`)
- [ ] USER REVIEW — scope developed, every gap approved: ready to wrap

## References

- PRD: [2026-12-15-orch-git-ssh-wrapper-prd.md](./2026-12-15-orch-git-ssh-wrapper-prd.md)
- Background changesets: [2026-12-10-worktree-fetch-settled-agent.md](../changesets/2026-12-10-worktree-fetch-settled-agent.md), [2026-12-10-key-unlock-agent-git-key.md](../changesets/2026-12-10-key-unlock-agent-git-key.md), [2026-12-10-key-unlock-target-git-key.md](../changesets/2026-12-10-key-unlock-target-git-key.md)
