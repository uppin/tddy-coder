# Changeset — the target connection key is settled on the daemon host before ssh

**Date:** 2026-12-09
**Status:** 🚧 In Progress
**Type:** Feature
**Complexity**: 4 — two crates (agent-launch, remote-shell), a spawned ssh -G / ssh-add as the OS user, start and reconnect paths
**PR:** #1195 (draft)

## Initial Discovery

See [2026-12-09-key-unlock-target-connection-key-initial-discovery.md](./2026-12-09-key-unlock-target-connection-key-initial-discovery.md).

## Prerequisites

| Entry | Verdict |
|---|---|
| `packages/tddy-agent-launch/docs/code-issues/oversized-file-remote-agent-launch.md`, `complexity-remote-agent-launch-launch-on-target.md` | ⚠ **During.** The connection settle is a call added in front of `launch_on_target`, in a module of its own. Add no branch inside it. |
| [2026-11-30-ssh-oneshots-have-no-remote-group-cleanup.md](../todo/2026-11-30-ssh-oneshots-have-no-remote-group-cleanup.md) | — **Unrelated.** The settle runs locally, on the daemon host. |
| `packages/tddy-agent-launch/docs/code-issues/oversized-file-opencode-cli-spawn-resume.md` (🚧 **Claimed** by the follow-up split branch after `#live-truth`) | ⚠ This node must **not** touch `opencode_cli_spawn/resume.rs`. It settles the key in the shell factory that resume already calls (`target_start_agent.rs` and its resume counterpart). If that turns out impossible, stop and ask. The operator chose to wait on the split for that file (n7). |

## Affected packages

- `tddy-agent-launch`: a new `target_connection_key.rs`, which `target_start_agent` and the resume
  and reconnect shell factory call before the `SshShell` is used.
- `tddy-remote-shell`: no change. `SshShell::alias()` already exists.

## Related documentation

- PRD: [2026-12-09-key-unlock-target-connection-key-prd.md](./2026-12-09-key-unlock-target-connection-key-prd.md)
- At wrap: `docs/ft/daemon/target-session-ssh-key.md` gets a new section, *The connection key*.

## Responsibility

This PR owns **the key the daemon host uses to reach a plain-ssh target**: when it is checked, who
is asked, and how long they wait.

Owned surface:

- `tddy-agent-launch`:
  `async fn settle_the_connection_key(host_shell: &dyn RemoteShell, target: &SshShell, prompting: KeyPrompting<'_>, loading: &KeyLoading) -> Result<(), Status>`. It calls `settle_key_for_ssh_host(host_shell, &SshDestination::to(alias), …)` with `KeySite::DaemonHost` (n1, #1187).
  - Its `prompting` comes from the existing `start_key_prompting` rule, with the wait set to
    `AtStart` for a start or resume and `MidSession` for a reconnect.
- `tddy-agent-launch`: `connection_destination(target: &SshShell) -> SshDestination` (the alias, via the existing `SshShell::alias()`)

## Boundaries

- It does **not** change `start_key_prompting`'s fail-fast rule for agent-tool starts. n7 owns that.
- It does not touch the target-side git key, which is the existing #1104 path, nor Coder targets.
- It does not edit `opencode_cli_spawn/resume.rs`. That file is claimed.

## Placement

**Streak:** `#key-unlock` — n6 of 7
**Unit:** stack `agent-key-loader`, position 5 of 6 (n1 · n2 · n4 · n5 · **n6** · n7)
**Base:** `feature/key-unlock/daemon-git-key` (n5)
**Why stacked:** it calls n1's loader for real.
**Flattening cost:** it does not depend on n2, n4 or n5.

## Dependencies

What each node this PR depends on delivers that this PR consumes. These surfaces are **theirs to
create**; implementing one here collides with the PR that owns it.

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| `n1` agent-key-loader | `settle_key_for_ssh_host`, `OsUserShell`, `KeyPrompting`, `PromptWait`, `KeyOperation::TargetConnection`, `KeyLifetime`, `KeyLoading`, `SshDestination` | the connection settle calls `settle_key_for_ssh_host(OsUserShell, alias, …)` | change the loader |

## Draft PR contract

The contract commit publishes the following. Each body is
`// TODO(target-connection-key): implement`.

- **`tddy-agent-launch` (`target_connection_key.rs`):**
  - `connection_destination(target: &SshShell) -> SshDestination`: the alias plus
    `SshShell::ssh_options()`.
  - `settle_the_connection_key(host_shell, target: &SshShell, prompting: tddy_ssh_key::KeyPrompting<'_>, loading: &KeyLoading) -> Result<(), Status>`.
- **No `tddy-remote-shell` change.** `SshShell::alias()` already exists, so pass 1's
  `ssh_host_alias()` accessor is dropped.
- **Green's wiring:** the call in front of `launch_on_target` and the resume and reconnect shell
  factory, with the prompting translated from `start_key_prompting`. That rule moves onto the new
  crate's `KeyPrompting` with n1's green. `opencode_cli_spawn/resume.rs` is still not touched.
- **The failing tests** listed below.

## Green wave

**Wave:** 2 of 3
**Greenable independently:** no. It needs n1's loader behaviour.
**Concurrent with:** n4 and n5, once n1 is green.
**Blocks:** nothing.

    n1 → n2      n1 ⇒ n4, n5, n6, n7      n2 ⇒ n4, n7      n4 ⇒ n7      (n3: standalone)

## Scope

- [x] Settle before a form start or resume uses its `SshShell` (`AtStart`), and before a reconnect
      (`MidSession`).
- [x] An agent-tool start fails fast with the connection key's refusal.
- [x] Skip the check for Coder and local shells.

## Technical changes

### State A

`SshShell` dials with `BatchMode=yes`, and a locked connection key is a hard failure (`ssh.rs:2`).

### State B

The settle runs on the daemon host as the OS user before the first dial. `BatchMode=yes` stays.

## Acceptance tests

**Status (pass 2):** written and run red. All five fail at this node's stubs. The operator approved them on 2026-12-09. Green (2026-12-10): 5/5.

| Test | File | Validates |
|---|---|---|
| `the_connection_destination_is_the_alias_with_the_options_every_dial_carries` | `packages/tddy-agent-launch/tests/target_connection_key_acceptance.rs` | destination |
| `a_form_start_with_a_locked_connection_key_asks_the_owner_and_loads_it_on_the_daemon_host` | same (throwaway login as the daemon host: real ssh-keygen and ssh-agent, stand-in `ssh -G`) | `TargetConnection`, `AtStart`, load, the check names the alias |
| `a_reconnect_asks_with_the_mid_session_wait` | same | `MidSession` |
| `an_agent_tool_start_fails_fast_naming_the_connection_key_the_alias_and_the_fix` | same | `FAILED_PRECONDITION`: key, alias, `ssh-add` |
| `a_connection_key_already_in_the_agent_raises_no_prompt` | same | fast path |

**Changed from pass 1:**
- **Dropped `a_coder_target_is_never_checked`.** The function takes an `SshShell`, so a Coder
  target cannot reach it. The type enforces the skip.
- **The daemon host is the login rig, not the sshd rig.** OpenSSH reads `~/.ssh/config` from the
  passwd home, so a real `ssh -G <alias>` would answer from the developer's own config. The rig
  stands in for `ssh -G` only.
- **"Then the start reaches the target"** is green's start-path test. The rig has no target to
  dial.

## Decisions & trade-offs

**Operator decision, 2026-12-09:** the daemon's ssh to a target is one of the four operations that
prompt.

**Operator decision, 2026-12-09:** the claimed `resume.rs` waits for its split. So this node keeps
out of that file.

## TODO

- [x] Record initial discovery
- [x] Cross-check `packages/*/docs/code-issues/` and `docs/dev/todo/` (Step 2b)
- [x] Create/update PRD documentation
- [x] Create changeset (this document)
- [x] Create failing acceptance tests
- [x] Run acceptance tests (verify they fail)
- [x] USER REVIEW — acceptance tests
- [x] TDD Red — write failing unit/integration tests
- [x] TDD Green — implement with quality code
- [x] Update documentation with progress
- [x] Repeat Red→Green→Update cycle until feature complete
- [x] Run the touched packages' tests (`./test -p {package}` per package) — verify 100% pass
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
- [ ] Linting and formatting (`cargo clippy -p {package} -- -D warnings`, `cargo fmt`)
- [ ] USER REVIEW — scope developed, every gap approved: ready to wrap

## Validation results

### /green (2026-12-10)

- `target_connection_key.rs`: both contract bodies implemented —
  `connection_destination` is `SshDestination::to(alias).with_options(SshShell::ssh_options())`,
  `settle_the_connection_key` delegates to `tddy_ssh_key::settle_key_for_ssh_host` and maps the
  refusal with `KeyRefusal::status()`.
- Wiring: the start settles in `start_cli_harness` right after `start_target_shell`, before
  `agent_to_launch`'s probe (the first dial); the resume and the reconnect settle in
  `resume_session_reporting_to`'s `AgentCli` branch, before either resume dispatch — `MidSession`
  for a re-attach-only reconnect, `AtStart` otherwise. A resume always has someone to ask
  (`FailFast` only with no askpass endpoint); the start keeps `start_key_prompting`'s fail-fast
  rule, extracted into a private helper both builders share, its behaviour unchanged.
- The daemon-host settle runs as the session's OS user (`OsUserShell` over `spawn_backend`, the
  agent socket from `WellKnownAgentSockets`), loading through `KeySite::DaemonHost` with the
  configured lifetime. `opencode_cli_spawn/resume.rs` untouched; `launch_on_target` untouched.
- Scoped gates: `--test target_connection_key_acceptance` 5/5; `--lib` 469/469;
  `--test target_git_key_acceptance` 10/10; `--test target_key_passphrase_acceptance` 7/7;
  `cargo check --tests -p tddy-agent-launch` and `-p tddy-session-lifecycle` clean;
  `cargo clippy -p tddy-agent-launch -- -D warnings` clean; `cargo fmt` applied. Breadth is CI's.
- Rebased onto `55a6c515f` (n5's CI fix); `origin/<base>..HEAD` is this PR's three commits only.

## Technical debt & production readiness

## Refactoring needed

### From /validate-changes

### From /validate-tests

### From /validate-prod-ready

### From /analyze-clean-code

## Validation results
