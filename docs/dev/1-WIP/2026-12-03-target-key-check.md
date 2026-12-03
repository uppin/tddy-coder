# Changeset: A target session's git key is checked at start, and agent forwarding is opt-in

**Date**: 2026-12-03
**Status**: 🚧 In Progress
**Type**: Feature
**Complexity**: 5 — six crates, a proto field, a persisted-record field, a spawned-process seam (`ssh`/`coder`, `ssh-keygen`, `ssh-agent`) and a deliberate behaviour change of every Coder target start
**Stack**: `#target-key` 1/3 — branch `fix/remote-session-ssh-key-resolution`, base `master`

## Initial Discovery

[2026-12-03-target-key-check-initial-discovery.md](./2026-12-03-target-key-check-initial-discovery.md)

## Prerequisites

### ✅ RESOLVED HERE — Coder-target sessions get no `SSH_AUTH_SOCK` — [`2026-11-28-coder-target-no-ssh-agent-forwarding.md`](../todo/2026-11-28-coder-target-no-ssh-agent-forwarding.md)

#1068 fixed the symptom by always forwarding. The entry's open proposals were *opt-in forwarding*
and *make the agent pane robust to tmux*. Both are delivered here:
- `forward_ssh_agent`, off by default;
- the stable `~/.ssh/tddy-agent.sock` link to the target's own agent;
- with forwarding on, a per-session link refreshed on every attach.

The wrap deletes the entry.

### ⚠ DURING — `packages/tddy-agent-launch/docs/code-issues/oversized-file-remote-agent-launch.md`

The file is 613 production lines against a 500 budget, unclaimed. This change adds only a
`transport_client_from` seam to it. The key check lives in a **new** module (`target_git_key.rs`)
so the file does not grow further.

### ⚠ DURING — `packages/tddy-agent-launch/docs/code-issues/oversized-file-cli-session-worktree.md`

The file is 544 production lines against a 500 budget, unclaimed. The check runs from
`start_cli_harness` (`cli_branch_starts.rs`), not inside `cut_worktree`, so this file is not touched.

### ⚠ DURING — `packages/tddy-remote-shell/docs/code-issues/oversized-file-coder.md`

The file is 524 production lines against a 500 budget, unclaimed. The forwarding choice is one
field, one builder and one conditional argument, a few lines. The pinned-agent decorator is a new
file, `pinned_agent.rs`.

### ⚠ DURING — `packages/tddy-agent-launch/docs/code-issues/complexity-remote-agent-launch-launch-on-target.md`

`launch_on_target` already takes 6 parameters against a budget of 5. It gets no new parameter:
the forwarding choice travels **on the shell** (`RemoteShell::agent_forwarding`).

### — Unrelated (read, not acted on)

- [`2026-10-17-daemon-git-over-ssh-beyond-the-clone-cannot-ask-for-a-passphrase.md`](../todo/2026-10-17-daemon-git-over-ssh-beyond-the-clone-cannot-ask-for-a-passphrase.md)
  is about the daemon host's git, not a target's.
- [`2026-09-06-loading-a-key-needs-a-privileged-socket-path.md`](../todo/2026-09-06-loading-a-key-needs-a-privileged-socket-path.md)
  is the supervised daemon host. On a target the shell already runs as the login whose agent it uses.

## Affected Packages

- [`tddy-remote-shell`](../../../packages/tddy-remote-shell/README.md) — `AgentForwarding`, the
  transports' forwarding choice, `RemoteShell::agent_forwarding`, `PinnedAgentShell`
- [`tddy-changeset`](../../../packages/tddy-changeset/README.md) — `SessionTarget.forward_agent`
  (persisted in `.session.yaml`)
- [`tddy-service`](../../../packages/tddy-service/README.md) — `StartSessionRequest.forward_ssh_agent = 52`
- [`tddy-tool-engine`](../../../packages/tddy-tool-engine/README.md) — `StartSessionArgs.forward_ssh_agent`
  and its schema
- [`tddy-agent-launch`](../../../packages/tddy-agent-launch/README.md) — `target_git_key`, the
  start and resume check, the transport client's agent socket, the forwarded tmux link
- `tddy-session-create-web` — only the parity fixture `start-session-tool-fields.json`, which
  `cargo test -p tddy-tool-engine` keeps current

## Related Feature Documentation

- [PRD-2026-12-03-target-session-ssh-key.md](../../ft/daemon/1-WIP/PRD-2026-12-03-target-session-ssh-key.md)

## Summary

On a target (an SSH alias or a Coder workspace), a session's git over SSH must not depend on
the operator's computer staying awake. A start or resume first asks the target whether the key git
will use works on its own: it has no passphrase, or it is in an agent on the target.

- **If it does not**, the start fails before anything exists, naming the target, the key, the git
  host and the fixes.
- **If it does**, every command the session runs there has `SSH_AUTH_SOCK=$HOME/.ssh/tddy-agent.sock`,
  a link the check keeps pointed at the target's own agent.
- **Forwarding the operator's agent** becomes the opt-in `forward_ssh_agent`. It is off by default,
  is saved with the target, and skips the check.

## Background

See the PRD § Background. In short:
- Coder always forwards (#1068).
- OpenSSH forwards whenever the operator's ssh config says so.
- `transport_client` always hands the daemon's `SSH_AUTH_SOCK` to the client.

So the agent's git dies with the connection, while its tmux session lives on.

## Scope

- [ ] `forward_ssh_agent` on `StartSessionRequest` and the `StartSession` tool, refused without a `target`
- [ ] The choice saved on the session's target record and honoured by every shell built from it
- [ ] OpenSSH `-o ForwardAgent=no|yes` and Coder `--forward-agent` only when opted in
- [ ] The transport client carries the daemon's `SSH_AUTH_SOCK` only for a forwarding shell
- [ ] A non-forwarding target shell pins `SSH_AUTH_SOCK=$HOME/.ssh/tddy-agent.sock` on every command
- [ ] The key check on the target, its refusal, and the link refresh
- [ ] Start and resume run the check before anything of the start (or re-wiring) exists
- [ ] A forwarding tmux run refreshes `~/.ssh/tddy-agent-<tmux session>.sock` to the forwarded
      socket on every attach
- [ ] A TODO for `spawn_conversation` dropping `target`, found during discovery

**Out of scope:**
- the New-session checkbox (node 2);
- the passphrase prompt and `ssh-add` on the target (node 3);
- any ssh-agent that tddy would start on a target (decided against).

## Technical Changes

### State A (Current)

- `CoderShell::interactive` always passes `--forward-agent`. `SshShell` passes no forwarding
  option, so the operator's `~/.ssh/config` decides.
- `transport_client` (`remote_agent_launch.rs:521`) copies the daemon's `SSH_AUTH_SOCK` into every
  transport client.
- `TARGET_BASE_ENV` gives the agent the target login's `SSH_AUTH_SOCK`, which is the forwarded socket.
- `start_cli_harness` checks the agent and tmux on the target before anything is created
  (`agent_to_launch`). It knows nothing of keys.
- `SessionTarget` (`tddy-changeset`) records only which machine: `Ssh { config_host }` or
  `Coder { account_id, owner, workspace, agent }`.
- `StartSessionRequest` has no forwarding field (last field `with_work_queue = 51`).

### State B (Target)

- **Transport.**
  - `AgentForwarding { Off (default), On }` is a property of a shell:
    - `SshShell` passes `-o ForwardAgent=no|yes` on both interactive and one-shot commands;
    - `CoderShell` passes `--forward-agent` only when `On`.
  - `RemoteShell::agent_forwarding()` reports it: default `Off`, delegated by `RecordedShell` and
    `PinnedAgentShell`.
  - `transport_client_from(shell, command, daemon_env)` adds the daemon's `SSH_AUTH_SOCK` only when the
    shell forwards.
- **Record.**
  - `SessionTarget::{Ssh, Coder}` each gain `forward_agent: bool`, serde default `false` and never
    written when false.
  - `SessionTarget::forwarding_agent(bool)` / `forwards_agent()` set and read it.
  - The proto `SessionTarget` is unchanged: the choice is the start's (`forward_ssh_agent`), not the
    machine's.
- **Shell construction.**
  - `shell_for_target` and `shell_for_coder_target` build the transport with the record's forwarding
    choice.
  - `shell_for_session_target` wraps a **non-forwarding** shell in `PinnedAgentShell`. Every command
    it runs, one-shot or interactive, is prefixed `SSH_AUTH_SOCK="$HOME/.ssh/tddy-agent.sock"; export SSH_AUTH_SOCK; `.
  - Start, resume, tabs, delete and the hook follower all build their shell through it, so all of
    them get this. A tmux `new-session` started from that shell takes the variable through tmux's
    default `update-environment`.
- **Key check** (`tddy_agent_launch::target_git_key`):
  - `git_ssh_host_of(url)` returns the host for `scp`-like and `ssh://` URLs and `None` otherwise.
  - `check_git_key_on_the_target(shell, git_url)` runs on the target through its login shell:
    - `ssh -G <host>`, keeping the `identityfile` entries;
    - for each file that exists: `ssh-keygen -y -P '' -f <file>` (no passphrase?), and the `.pub`'s
      `SHA256:` fingerprint;
    - the target's own agent: the login's `SSH_AUTH_SOCK`, then `$XDG_RUNTIME_DIR/ssh-agent.socket`,
      `$XDG_RUNTIME_DIR/gcr/ssh`, `$XDG_RUNTIME_DIR/openssh_agent`, `$HOME/.ssh/agent.sock`. The first
      that `ssh-add -l` reaches wins (exit 0 or 1), and the link itself is never a candidate;
    - its identities (`ssh-add -l -E sha256`).
  - It decides:
    - **usable** if any key has no passphrase, if any key's fingerprint is in that agent, or if no
      identity file exists and the agent holds at least one identity;
    - **refused** otherwise: `TargetKeyRefusal::{NoKey, PassphraseWithoutAgent, NotLoaded, NoPublicHalf}`,
      `FAILED_PRECONDITION`, each naming the target address, the git host, the key and the fix.
  - When an agent was found (on success, and on a `NotLoaded` refusal alike), `mkdir -p ~/.ssh && ln -sfn <agent> ~/.ssh/tddy-agent.sock`.
  - The result is `Result<TargetGitKey, TargetKeyCheckFailure>`, and `TargetKeyCheckFailure::{Refused(TargetKeyRefusal), Unreachable(RemoteShellError)}` is **typed**: node 3 acts on `Refused(NotLoaded { key, agent, .. })`. `TargetKeyCheckFailure::status()` is the start's refusal: `FAILED_PRECONDITION`, or `UNAVAILABLE` with the transport's reason for an unreachable target.
  - `require_the_git_key_on_the_target(shell, git_url)` (`target_start_agent.rs`) skips all of this
    for a forwarding shell.
- **Start and resume.**
  - `start_cli_harness` runs `require_the_git_key_on_the_target` right after `agent_to_launch`. The
    URL is the registered project's `git_url`, or for a `repo_path` start
    `git -C <repo> remote get-url origin` on the target.
  - Resume runs it with the worktree's `origin` on the target, before anything is re-wired.
  - `start_target_shell` and the start's `CliSessionStart.target` set `forwarding_agent(req.forward_ssh_agent)`.
- **Forwarded tmux.**
  - `with_forwarded_agent_link(tmux_session, command)` prefixes
    `mkdir -p "$HOME/.ssh"; ln -sfn "$SSH_AUTH_SOCK" "$HOME/.ssh/tddy-agent-<tmux session>.sock"; SSH_AUTH_SOCK=…; export SSH_AUTH_SOCK; `.
  - It is applied to the session's tmux command, a target agent or shell tab's tmux command, and the
    re-attach command, when the shell forwards. Each attach repoints the pane's stable path at
    the live connection's socket.
- **Validation.**
  - `refuse_a_target_combination` refuses `forward_ssh_agent` without a `target`, `INVALID_ARGUMENT`
    naming the field.
  - The tool schema offers `forward_ssh_agent` only together with `target`.

### Delta (What's Changing)

#### tddy-remote-shell
- New `src/agent_forwarding.rs`: `AgentForwarding`.
- `lib.rs`: `RemoteShell::agent_forwarding` default method, plus the re-exports.
- `ssh.rs`: `SshShell::forwarding_agent`, and the `ForwardAgent` option on `command` and `interactive`.
- `coder.rs`: `CoderShell::forwarding_agent`, and a conditional `--forward-agent` on `command` and `interactive`.
- `recorded.rs`: delegate `agent_forwarding`.
- New `src/pinned_agent.rs`: `TDDY_AGENT_LINK`, `command_with_pinned_agent`, `PinnedAgentShell`.
- `in_memory.rs` (test-support): `InMemoryShell::forwarding_agent`.

#### tddy-changeset
- `session_target.rs`: `forward_agent` on both variants, plus `forwarding_agent` and `forwards_agent`.

#### tddy-service
- `session.proto`: `bool forward_ssh_agent = 52;`.

#### tddy-tool-engine
- `start_session_args.rs`: the field and its `into_request` mapping.
- `start_session_args/schema.rs`: the property, with a `target` dependency.
- The web parity fixture.

#### tddy-agent-launch
- New `src/target_git_key.rs`.
- `target_start_agent.rs`: `require_the_git_key_on_the_target`.
- `cli_branch_starts.rs`: the call, and the forwarding choice onto the target.
- `opencode_cli_spawn/resume.rs`: the call on resume.
- `opencode_cli_spawn/session_start.rs`: the pinned wrapping.
- `remote_agent_launch/target.rs` and `coder_target.rs`: forwarding onto the transports.
- `remote_agent_launch.rs`: `transport_client_from`.
- `remote_agent_launch/target_tmux_tab.rs`: `forwarded_agent_link` and `with_forwarded_agent_link`, plus their three uses.
- `start_request_checks.rs`: the refusal.

## Implementation Milestones

- [ ] Transport forwarding choice + `agent_forwarding()` (remote-shell tests green)
- [ ] `PinnedAgentShell` (its acceptance tests green)
- [ ] `SessionTarget.forward_agent` round-trip (changeset tests green)
- [ ] Proto field + tool arg + schema + parity fixture (tool-engine tests green)
- [ ] `target_git_key` probe, decision, refusal text and link (real-tool acceptance green)
- [ ] Shell construction honours the record; transport client's socket (agent-launch unit tests green)
- [ ] Start and resume run the check; forwarded tmux link applied (wiring tests written in a second
      red cycle, then green)

## Testing Plan

### Testing Strategy

- **The key check is tested with the real OpenSSH tools.** `tests/target_git_key_acceptance.rs`
  runs it against `LocalShell` in a throwaway target login:
  - a temp `HOME` and `XDG_RUNTIME_DIR`, short paths under `/tmp` because socket paths are limited
    to about 104 bytes;
  - a stand-in login shell (`-lc` → `/bin/sh -c`, the pattern of
    `remote_agent_launch.rs::tests::a_login_shell`), so no profile resets `PATH`;
  - real `ssh-keygen` keys, with and without a passphrase;
  - a real `ssh-agent -a <socket>`, killed by its recorded PID on drop.
  - Only `ssh -G` is a stand-in `ssh` on `PATH` that prints a canned `identityfile` list. Real
    `ssh -G` reads the passwd home's `~/.ssh/config` and ignores `$HOME`, so it cannot be made
    hermetic.
- **Transport argv, the pinned prefix, the forwarded link, the record round-trip and the request
  checks** are unit tests in their own crates. Wherever a command's effect can be observed by
  running it with `/bin/sh`, it is run, not string-matched.
- **The tool**: the existing parity tests (`start_session_args_parity.rs`) fail until the new
  proto field is offered. New schema and mapping tests pin the dependency on `target`.

### Coverage Requirements

Every refusal variant has a test asserting its message names target, git host, key and fix. Both
forwarding states are covered for each transport, for the transport client, and for the record.

## Acceptance Tests

### tddy-remote-shell
- `src/ssh.rs` (unit):
  - `an_interactive_ssh_does_not_forward_the_agent_by_default`
  - `an_interactive_ssh_forwards_the_agent_when_opted_in`
  - `a_one_shot_ssh_carries_the_forwarding_choice`, run against a stand-in `ssh` that prints its argv
- `tests/coder_shell_acceptance.rs`:
  - `the_interactive_command_opens_a_terminal_on_the_workspace` is **updated**: no `--forward-agent` by default
  - `the_interactive_command_forwards_the_agent_when_opted_in`
- `tests/pinned_agent_shell_acceptance.rs`:
  - `a_command_run_through_a_pinned_shell_sees_the_stable_agent_link` (real `LocalShell`)
  - `the_stable_link_is_exported_to_the_programs_a_command_starts` (real `LocalShell`)
  - `an_interactive_command_through_a_pinned_shell_is_given_the_stable_agent_link`
  - `a_pinned_shell_keeps_its_inner_shells_address_and_forwarding_choice`
  - `a_file_written_through_a_pinned_shell_is_written_on_the_inner_shell`

### tddy-changeset
- `src/session_target.rs` (unit):
  - `a_target_reached_with_the_operators_agent_records_it`
  - `a_target_reached_without_forwarding_writes_no_forwarding_field`
  - `a_target_recorded_before_the_choice_existed_reads_as_not_forwarding`
  - `naming_a_workspace_agent_keeps_the_forwarding_choice`

### tddy-tool-engine
- `tests/start_session_args_parity.rs`: the existing parity tests, now including `forward_ssh_agent`
- `tests/start_session_schema.rs`:
  - `forward_ssh_agent_is_offered_only_together_with_a_target`
  - `the_forwarding_choice_reaches_the_start_request`

### tddy-agent-launch
- `tests/target_git_key_acceptance.rs` (real OpenSSH tools):
  - `a_key_without_a_passphrase_is_usable_without_the_operators_agent`
  - `a_passphrase_key_already_in_the_targets_agent_is_usable`
  - `the_stable_link_points_at_the_targets_own_agent`
  - `a_passphrase_key_on_a_target_with_no_agent_is_refused_naming_target_key_and_fixes`
  - `a_passphrase_key_missing_from_the_targets_agent_is_refused_naming_ssh_add`
  - `the_key_checked_is_the_identity_file_the_targets_ssh_config_names`
  - `an_identity_in_the_targets_agent_answers_when_no_identity_file_exists`
  - `an_https_remote_needs_no_key_check`
  - `an_unreachable_target_is_unavailable_rather_than_a_key_problem`
  - `a_key_missing_from_the_targets_agent_is_refused_typed_and_the_link_points_at_that_agent`
- `src/target_git_key.rs` (unit):
  - `the_git_host_of_an_scp_like_url`
  - `the_git_host_of_an_ssh_url_with_user_and_port`
  - `an_https_or_local_url_has_no_ssh_host`
  - `a_refusal_without_an_agent_names_target_host_key_and_every_fix`
  - `a_refusal_for_a_key_the_agent_lacks_names_ssh_add_on_the_target`
- `src/target_start_agent_tests.rs`:
  - `a_session_that_forwards_the_operators_agent_is_not_asked_about_its_key`
  - `a_recorded_target_that_forwards_is_reached_with_forwarding`
  - `a_recorded_target_that_does_not_forward_is_reached_through_the_stable_agent_link`
- `src/start_request_checks_unit_tests.rs`:
  - `forwarding_the_agent_without_a_target_is_refused_naming_the_field`
- `src/remote_agent_launch.rs` (unit):
  - `the_transport_client_is_not_given_the_daemons_agent_when_the_shell_does_not_forward`
  - `the_transport_client_is_given_the_daemons_agent_when_the_shell_forwards`
- `src/remote_agent_launch/target_tmux_tab_tests.rs`:
  - `a_forwarded_attach_points_the_sessions_stable_link_at_the_live_socket`
  - `a_second_forwarded_attach_repoints_the_link_at_the_new_socket`
  - `each_tmux_session_has_a_forwarded_link_of_its_own`

Support: `tests/target_login_support/mod.rs` (`a_target_login()`: throwaway login, real
`ssh-keygen` / `ssh-agent` / `ssh-add`, stand-in `ssh -G`).

**Red verified 2026-12-03 (scoped, macOS):** every test above fails, panicking at its `todo!()` or
on a wrong value. Exceptions that already pass, by design:
- `the_interactive_command_forwards_the_agent_when_opted_in` (Coder forwards today);
- `the_transport_client_is_given_the_daemons_agent_when_the_shell_forwards` (today it is always given);
- `a_pinned_shell_keeps_its_inner_shells_address_and_forwarding_choice` and
  `a_file_written_through_a_pinned_shell_is_written_on_the_inner_shell` (delegation only);
- the parity suite's web-fixture test (the tool does not offer the field yet).

Commands:
- `./dev cargo test -p tddy-remote-shell --no-fail-fast --test pinned_agent_shell_acceptance --test coder_shell_acceptance`
- `./dev cargo test -p tddy-remote-shell --lib -- ssh::tests`
- `./dev cargo test -p tddy-changeset --lib -- session_target`
- `./dev cargo test -p tddy-tool-engine --no-fail-fast --test start_session_schema --test start_session_args_parity`
- `./dev cargo test -p tddy-agent-launch --no-fail-fast --lib --test target_git_key_acceptance`

**Second red cycle (written in `/green`, before the wiring):** a start refused by the key check
creates no worktree and no record. A resume runs the check. Both use the `cli_branch_starts` /
`resume` test harness, which needs the `#target-start-agent` fixtures.

## Technical Debt & Production Readiness

## Decisions & Trade-offs

- **The forwarding choice is saved on the target record (`SessionTarget.forward_agent`), not as a new
  `SessionMetadata` field.**
  - Why: `SessionMetadata` has no `Default` and about 158 struct-literal sites, so a new field there
    would be a large mechanical edit in the contract commit. On the target, it is one field per
    variant plus `..` in 11 patterns.
  - It also means `shell_for_session_target` honours the choice at every call site (start, resume,
    tabs, delete, hooks) with no signature change.
  - The proto `SessionTarget`, which identifies a machine and its derived host, is left without it.
- **The host agent is pinned with a shell decorator (`PinnedAgentShell`) plus tmux's default
  `update-environment`**, not an explicit `SSH_AUTH_SOCK` in the agent's `env -i` list.
  - The decorator covers the clone, the git commands, the agent, its tabs and re-attach in one place.
  - The explicit-env alternative needs the target's `$HOME` resolved before launch, and threads one
    more value through `launch_on_target`, which is already over its parameter budget.
  - Accepted risk: a target login profile that re-exports `SSH_AUTH_SOCK` wins inside the agent.
    That variable then points at the host's own agent anyway, which still works.
- **The check is static** (`ssh-keygen -y -P ''` and an agent fingerprint match), not a live `ssh -T`
  probe: no network, no host-specific exit codes (operator's choice).
- **No ssh-agent is started on a target** (operator's choice). A passphrase key with no agent is
  refused with the fixes.
- **A forwarding session skips the check, and its choice persists** (operator's choice).
- **Until node 3, a key not loaded into an existing target agent is refused** naming `ssh-add <key>`,
  rather than prompting (operator approved the PRD with this).
- **Complexity 5**: the boundary is wide, but each crate's change is small, and the parts cannot
  ship apart. Forwarding off without the check would silently break git, and the check without
  forwarding off would be meaningless.

## Stack Node

## Responsibility

The daemon side of `#target-key`:
- forwarding is opt-in, through the transports, the record, the proto and the `StartSession` tool;
- the key check at start and resume, with its refusal;
- the stable agent link;
- the forwarded per-session link for tmux.

## Boundaries

- No web change, apart from the tool parity fixture regenerated by `cargo test -p tddy-tool-engine`.
- No passphrase prompt and no `ssh-add` on the target.
- No change to the tddy-host `AddHostKey` / host-prompt RPCs.
- `spawn_conversation` keeps ignoring `target` (recorded as a TODO); fixing it is not this node's.

## Placement

**Streak:** `#target-key` — n1 of 3
**Unit:** stack `target-key` — position 1 of 3 (**n1** · n2 `feature/target-key/forward-agent-checkbox` · n3 `feature/target-key/key-passphrase`)
**Base:** `master`
**Why stacked:** n2 consumes `forward_ssh_agent` and the tool fixture, and n3 consumes the typed
refusal and the real check. The branch keeps its pre-streak name, `fix/remote-session-ssh-key-resolution`:
renaming a PR's head branch closes the PR.

## Dependencies

- `master` only. No predecessor in the stack.

## Draft PR contract

Commit 2 publishes, with bodies that `todo!()` where the behaviour is the node's:
- **tddy-remote-shell:** `AgentForwarding`, `RemoteShell::agent_forwarding`,
  `SshShell::forwarding_agent` / `CoderShell::forwarding_agent`, `PinnedAgentShell` /
  `command_with_pinned_agent` / `TDDY_AGENT_LINK`, `InMemoryShell::forwarding_agent`;
- **tddy-changeset:** `SessionTarget.forward_agent` / `forwarding_agent` / `forwards_agent`;
- **tddy-service:** `StartSessionRequest.forward_ssh_agent`;
- **tddy-tool-engine:** `StartSessionArgs.forward_ssh_agent`;
- **tddy-agent-launch:** `tddy_agent_launch::target_git_key::{git_ssh_host_of,
  check_git_key_on_the_target, TargetGitKey, TargetKeyRefusal, TargetKeyCheckFailure}`, `with_forwarded_agent_link` /
  `forwarded_agent_link`.

It also publishes every acceptance test above, failing.

Node 2 consumes `StartSessionRequest.forward_ssh_agent` and the refusal message format. Node 3
consumes `TargetKeyRefusal::NotLoaded`, which names the key path and agent socket it will load into.

## Green wave

**Wave:** 1 of 2
**Greenable independently:** yes. Every test uses this node's own surface, `InMemoryShell`, or
real OpenSSH tools on this machine.
**Concurrent with:** none in wave 1.
**Blocks:**
- n2: its parity spec needs this node's tool to offer `forward_ssh_agent`, and the fixture to be
  regenerated.
- n3: it acts on this node's typed `NotLoaded` refusal, and its acceptance suite runs the real check.

    n1 ⇒ n2      n1 ⇒ n3      n2, n3: none (flattened into one line)

## Refactoring Needed

### From @ft-dev (Acceptance Test Creation)
### From @red (TDD Red Phase)
### From @validate-changes (Change Validation)
### From @validate-tests (Test Quality)
### From @prod-ready (Production Readiness)
### From @analyze-clean-code (Code Quality)
### From @refactor (Completed Refactorings)

## Validation Results

### /validate-changes
### /validate-tests
### /validate-prod-ready
### /analyze-clean-code

## TODO

- [x] Record initial discovery (`2026-12-03-target-key-check-initial-discovery.md`)
- [x] Cross-check `packages/*/docs/code-issues/` and `docs/dev/todo/` for items this change touches (Step 2b)
- [x] Create/update PRD documentation
- [x] Create changeset (this document)
- [x] Create failing acceptance tests
- [x] Run acceptance tests (verify they fail)
- [x] USER REVIEW — acceptance tests (approved 2026-12-03)
- [x] TDD Red — write failing unit/integration tests
- [ ] TDD Green — implement with quality code
- [ ] Update documentation with progress
- [ ] Repeat Red→Green→Update cycle until feature complete
- [ ] Run the touched packages' tests (`./test -p tddy-remote-shell -p tddy-changeset -p tddy-tool-engine -p tddy-agent-launch`) — verify 100% pass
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
- [ ] Linting and formatting (`cargo clippy -p <pkg> -- -D warnings` per touched package, `cargo fmt`)
- [ ] USER REVIEW — scope developed, every gap approved: ready to wrap
