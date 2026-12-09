# Changeset — the target connection key is settled on the daemon host before ssh

**Date:** 2026-12-09
**Status:** 🚧 In Progress
**Type:** Feature
**Complexity**: 4 — two crates (agent-launch, remote-shell), a spawned ssh -G / ssh-add as the OS user, start and reconnect paths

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
- `tddy-remote-shell`: `SshShell::ssh_host_alias()`, an accessor, so the settle reads the alias the
  shell will dial.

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
- `tddy-remote-shell`: `SshShell::ssh_host_alias(&self) -> &str`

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

- `settle_the_connection_key`, with its body as `// TODO(target-connection-key): implement`
- `SshShell::ssh_host_alias`
- the failing tests below

## Green wave

**Wave:** 2 of 3
**Greenable independently:** no. It needs n1's loader behaviour.
**Concurrent with:** n4 and n5, once n1 is green.
**Blocks:** nothing.

    n1 → n2      n1 ⇒ n4, n5, n6, n7      n2 ⇒ n4, n7      n4 ⇒ n7      (n3: standalone)

## Scope

- [ ] Settle before a form start or resume uses its `SshShell` (`AtStart`), and before a reconnect
      (`MidSession`).
- [ ] An agent-tool start fails fast with the connection key's refusal.
- [ ] Skip the check for Coder and local shells.

## Technical changes

### State A

`SshShell` dials with `BatchMode=yes`, and a locked connection key is a hard failure (`ssh.rs:2`).

### State B

The settle runs on the daemon host as the OS user before the first dial. `BatchMode=yes` stays.

## Acceptance tests

| Test | File | Validates |
|---|---|---|
| `a_form_start_with_a_locked_connection_key_asks_the_owner_then_reaches_the_target` | `packages/tddy-agent-launch/tests/target_connection_key_acceptance.rs` | `TargetConnection`, 120 s, load, connect |
| `a_reconnect_asks_with_the_mid_session_wait` | same | 10 min |
| `an_agent_tool_start_fails_fast_naming_the_connection_key` | same | fail fast |
| `a_connection_key_in_the_agent_raises_no_prompt` | same | fast path |
| `a_coder_target_is_never_checked` | same | skip |

The real-process case uses the `clone_askpass_acceptance` sshd rig as the "target", through an ssh
config alias.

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
- [ ] Create failing acceptance tests
- [ ] Run acceptance tests (verify they fail)
- [ ] USER REVIEW — acceptance tests
- [ ] TDD Red — write failing unit/integration tests
- [ ] TDD Green — implement with quality code
- [ ] Update documentation with progress
- [ ] Repeat Red→Green→Update cycle until feature complete
- [ ] Run the touched packages' tests (`./test -p {package}` per package) — verify 100% pass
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

## Technical debt & production readiness

## Refactoring needed

### From /validate-changes

### From /validate-tests

### From /validate-prod-ready

### From /analyze-clean-code

## Validation results
