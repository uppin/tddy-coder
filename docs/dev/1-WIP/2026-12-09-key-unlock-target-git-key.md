# Changeset — target agents' git and agent-tool starts ask the owner through the inbox

**Date:** 2026-12-09
**Status:** 🚧 In Progress
**Type:** Feature
**Complexity**: 5 — target transport (remote tool env over HTTP/LiveKit), start and resume paths, a claimed file gating part of it, three crates
**PR:** #1196 (draft)

## Initial Discovery

See [2026-12-09-key-unlock-target-git-key-initial-discovery.md](./2026-12-09-key-unlock-target-git-key-initial-discovery.md).

## Prerequisites

| Entry | Verdict |
|---|---|
| `packages/tddy-agent-launch/docs/code-issues/oversized-file-opencode-cli-spawn-resume.md` (🚧 **Claimed by** the follow-up split branch after `#live-truth`; lands after #1180) | **Operator decision 2026-12-09: wait for the split.** The agent-tool **resume** half of this node is not greened until that split has landed and this branch is rebased onto it. The start half and the target wrapper do not touch the file and may go ahead. **Before green**, check that the claim names an open PR. If none exists yet, report it rather than guessing. |
| [2026-10-17-daemon-git-over-ssh-beyond-the-clone-cannot-ask-for-a-passphrase.md](../todo/2026-10-17-daemon-git-over-ssh-beyond-the-clone-cannot-ask-for-a-passphrase.md) | — Reference only. n5 claims it. This node removes the "never asks an agent-tool start" sentence from its target answer, so n5's wrap deletes an entry that is accurate in full. |
| [2026-11-30-ssh-oneshots-have-no-remote-group-cleanup.md](../todo/2026-11-30-ssh-oneshots-have-no-remote-group-cleanup.md) | ⚠ **During.** `ssh-add` on the target runs through `exec_streamed`, as #1104 does. No new one-shot is added. |
| `docs/ft/daemon/target-session-ssh-key.md` stale | ✅ Brought current here. |

## Affected packages

- `tddy-agent-launch`
  - `target_start_agent.rs`: `start_key_prompting` asks the owner of the orchestrator's session
    instead of returning `FailFast`.
  - the resume counterpart, **gated** on the split.
  - the target session's `ssh-key` handler.
  - `GIT_SSH_COMMAND` in the target agent's environment.
- `tddy-tools`
  - `git-ssh` reaches the daemon over `RemoteToolEnv` when the session pointer is a target's.
- `tddy-session-lifecycle` / `tddy-daemon-rpc`
  - The remote tool route serves the `ssh-key` request for a target session. The exact crate is
    confirmed at red.

## Related documentation

- PRD: [2026-12-09-key-unlock-target-git-key-prd.md](./2026-12-09-key-unlock-target-git-key-prd.md)
- At wrap: `docs/ft/daemon/target-session-ssh-key.md`.

## Responsibility

This PR owns **target sessions' mid-session key** and **agent-tool starts and resumes asking
instead of failing fast**.

Owned surface:

- `tddy-agent-launch`
  - `TargetSshKeyHandler { owner, session_id, target_shell, asker, loading }::answer(SshKeyRequest)`.
    It calls `settle_key_for_ssh_host` on the target shell with the request's destination,
    `MidSession`, `AgentGit` and `KeyLoading { lifetime, site: Target }` (n1, #1187).
  - The new `start_key_prompting` rule: an orchestrator start gives
    `AskOperator { operator: <owner of the orchestrator's session>, wait: MidSession }`.
- `tddy-tools`
  - The `git-ssh` remote transport branch (the request over `TDDY_REMOTE_*`).

## Boundaries

- Reuses n4's wrapper, `SshKeyRequest`/`SshKeyResponse` and the argv parse **as they are**.
- Reuses n1's loader. Reuses n2's notification.
- Does not touch the connection key (n6) or the daemon's own git (n5).
- **Does not edit `opencode_cli_spawn/resume.rs` until its split lands.**

## Placement

**Streak:** `#key-unlock` — n7 of 7
**Unit:** stack `agent-key-loader` — position 6 of 6 (n1 · n2 · n4 · n5 · n6 · **n7**)
**Base:** `feature/key-unlock/target-connection-key` (n6)
**Why stacked:** it extends n4's wrapper and request, and its tests need n1's and n2's behaviour.
**Flattening cost:** it does not need n5 or n6.

## Dependencies

What each node this PR depends on delivers that this PR consumes. These surfaces are **theirs to
create**; implementing one here collides with the PR that owns it.

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| `n1` agent-key-loader | `settle_git_key`, `KeyPrompting`, `PromptWait::MidSession`, `PromptContext`, `KeyLifetime`, `KeyLoading`, `KeySite::Target` | the target handler and the start rule | change the loader |
| `n2` prompt-inbox | `PENDING_PASSPHRASE` notification | the "orchestrator sees it waiting" tests | touch the inbox |
| `n4` agent-git-key | `tddy-tools git-ssh`, `SshKeyRequest`/`SshKeyResponse`, `request_ssh_key_from`, `parse_ssh_destination` | adds the remote transport branch and a target-side handler | change the request shape or the local handler |

## Draft PR contract

The contract commit publishes the following. Each body is `// TODO(target-git-key): implement`.

- **`activity.proto`:** `rpc SettleOwnSshKey(SettleOwnSshKeyRequest) returns (SettleOwnSshKeyResponse)`,
  with `SettleOwnSshKeyRequest { session_id, hook_token, os_user, host, options }` and
  `OwnSshKeyOutcome { READY, REFUSED, EXPIRED, CANCELLED }`. The target agent's wrapper reaches its
  daemon over the same own-session path `tddy-tools rename-session` and `notify` use. That
  confirms the route pass 1 left open: the activity service, authenticated by the hook token.
- **`tddy-session-activity`:**
  - `service::own_session_ssh_key::{OwnSessionSshKeys, SharedOwnSessionSshKeys}`
  - `ActivityServiceImpl::with_own_session_ssh_keys`
  - `settle_own_ssh_key_impl`
  - `PeerRoutedActivity` delegates the RPC locally, as it does `RenameOwnSession`.
- **`tddy-agent-launch`:**
  - `target_ssh_key::TargetSshKeyHandler { owner, session_id, target_shell, asker, loading }`,
    implementing n4's `SshKeyHandler`.
  - The daemon-wide `OwnSessionSshKeys` that resolves a session's target shell and owner, and
    builds the handler, is green's.
- **`tddy-tools`:** `git_ssh::request_ssh_key_over_the_daemon(&NotifySession, &SshKeyRequest)`, the
  remote branch `run_git_ssh` takes when there is no `TDDY_SOCKET`.
- **The start rule:** `a_start_by_an_agent_tool_fails_fast` becomes
  `a_start_by_an_agent_tool_asks_the_orchestrators_owner`. Green changes `start_key_prompting`.
- **The failing tests** listed below.

## Green wave

**Wave:** 3 of 3
**Greenable independently:** no. It needs n4's wrapper behaviour, plus n1 and n2.
**Concurrent with:** none.
**Blocks:** nothing.
**External gate:** the resume half waits for the `opencode_cli_spawn/resume.rs` split (operator,
2026-12-09).

    n1 → n2      n1 ⇒ n4, n5, n6, n7      n2 ⇒ n4, n7      n4 ⇒ n7      (n3: standalone)

## Scope

- [x] Target agent env: `GIT_SSH_COMMAND` points at the wrapper. `tddy-tools` is already on the
      target. (`the_target_agent_environment_routes_git_ssh_through_the_wrapper` — the wrapper env
      was already composed into `remote_agent_command`; the test asserts it.)
- [x] The wrapper's remote branch, and the daemon-side target handler.
- [x] Agent-tool start asks the owner (inbox, `MidSession`).
- [ ] Agent-tool resume asks the owner. ⛔ Gated on the split.
- [ ] Rewrite `target-session-ssh-key.md`.

## Technical changes

### State A

- `start_key_prompting` returns `FailFast` for an `orchestrator_session_id` start
  (`target_start_agent.rs:155`).
- A target agent's git uses the target's ssh with no help.

### State B

As the PRD describes.

## Acceptance tests

**Status (pass 2):** written and run red. The operator approved them on 2026-12-09. All seven fail: six at this node's stubs, and the
start-rule test on its assertion.

| Test | File | Validates |
|---|---|---|
| `a_target_agents_push_with_the_key_gone_asks_the_owner_and_loads_it_on_the_target` | `packages/tddy-agent-launch/tests/target_agent_git_ssh_acceptance.rs` (throwaway login: real ssh-keygen and ssh-agent) | `AgentGit`, `MidSession`, `ssh-add -t 28800` on the target, `Ready` |
| `a_forwarded_agent_session_never_asks` | same | forwarding skip; nothing runs on the target |
| `a_cancelled_prompt_fails_the_target_agents_git_at_once` | same | `Cancelled`, nothing loaded |
| `an_agent_on_a_target_settles_its_own_sessions_key_through_the_host` | `packages/tddy-session-activity/tests/own_session_ssh_key_acceptance.rs` | the RPC, the hook-token auth and the port |
| `a_refusal_reaches_the_agent_with_its_reason` | same | `REFUSED` with its reason |
| `a_wrong_hook_token_is_refused_and_the_host_is_never_asked` | same | auth |
| `a_start_by_an_agent_tool_asks_the_orchestrators_owner` | `packages/tddy-agent-launch/src/target_start_agent/tests.rs` (unit) | replaces the fail-fast case |

**Changed from pass 1, with what the code showed:**
- **Resume, ⛔ still gated.** The resume rule is an inline `match` in the claimed
  `opencode_cli_spawn/resume.rs`, and it **already asks its caller** whenever there is one. It has
  no agent-tool check, so an agent-tool resume does not fail fast today. What remains for it is
  the mid-session wait and the `AgentGit`/`Clone` context, which come with n1's migration onto the
  new `KeyPrompting`. That edit is inside the claimed file, so green writes
  `an_agent_tool_resume_asks_the_owner_too` after the split. No test seam is added to the claimed
  file now.
- **Added after pass 2's review:**
  - `the_target_agent_environment_routes_git_ssh_through_the_wrapper`, in
    `target_agent_git_ssh_acceptance.rs`. It is red until the session's git environment carries
    the wrapper (n4's green), and it pins that `remote_agent_command` carries it to the target.
  - `git_ssh_on_a_target_asks_over_the_daemon_then_runs_ssh_in_batch_mode` and
    `a_refusal_from_the_daemon_exits_non_zero_with_its_reason_and_ssh_never_runs`, in
    `packages/tddy-tools-cli/tests/git_ssh_over_daemon_cli.rs`. They run against a fake activity
    service on the agent-tool socket, built as `notify_cli_acceptance.rs` builds it.
- **`a_cancelled_tool_start_prompt_fails_the_start_with_a_readable_error`** is covered by
  `a_cancelled_prompt_fails_the_target_agents_git_at_once` and by n1's refusal tests.

## Decisions & trade-offs

These are operator decisions (2026-12-09):

- Mid-session target git prompts.
- Tool-started starts prompt the owner through the inbox.
- The claimed resume file waits for its split.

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

### /validate-changes (2026-12-10, green verified)

- Stack gate: rebased onto `origin/feature/key-unlock/target-connection-key` `8903944dd`;
  `origin/<base>..HEAD` is this PR's six commits only; no parent-owned file touched or deleted.
- Scoped local gates (packages touched): `tddy-agent-launch`
  (`--test target_agent_git_ssh_acceptance` 4/4, `--lib target_start_agent` 15/15),
  `tddy-session-activity` (`--test own_session_ssh_key_acceptance` 3/3), `tddy-tools`
  (`--test git_ssh_unit` 4/4), `tddy-tools-cli` (`--test git_ssh_over_daemon_cli` 2/2);
  `cargo check --tests -p tddy-session-lifecycle` compiles (suite left to CI). `cargo fmt` clean;
  `cargo clippy -D warnings` clean on all five touched packages.
- All seven operator-approved red tests pass; the eighth (the gated resume test) stays deferred
  with the split, as recorded above.
- Stub sweep: no `TODO(target-git-key)` remains; the remaining TODOs in the touched packages are
  other efforts'.
- Boundaries: nothing from `## Dependencies` implemented here; no n5/n6 surface touched;
  `opencode_cli_spawn/resume.rs` untouched.
