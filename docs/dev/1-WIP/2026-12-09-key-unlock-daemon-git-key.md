# Changeset — daemon-run git asks its caller for a locked key

**Date:** 2026-12-09
**Status:** 🚧 In Progress
**Type:** Feature
**Complexity**: 4 — three crates (worktree-service, daemon-rpc, git), adapter seams (spawned git as the OS user), no proto change
**PR:** #1193 (draft)

## Initial Discovery

See [2026-12-09-key-unlock-daemon-git-key-initial-discovery.md](./2026-12-09-key-unlock-daemon-git-key-initial-discovery.md).

## Prerequisites

| Entry | Verdict |
|---|---|
| [2026-10-17-daemon-git-over-ssh-beyond-the-clone-cannot-ask-for-a-passphrase.md](../todo/2026-10-17-daemon-git-over-ssh-beyond-the-clone-cannot-ask-for-a-passphrase.md) | ✅ **RESOLVED HERE.** It covers fetch, push, worktree sync and the coordinate clone. Each now has an operator answer: the caller asks, and with no caller the operation fails readably. It also has a deadline: 120 s at start, 10 min mid-session. **This node claims the entry and deletes it at wrap.** n4 and n7 cover the agent's git, which the entry does not list. |
| `packages/tddy-daemon-rpc/docs/code-issues/complexity-project-coordinate-handlers-add-project-to-host-at-project-coordinate.md` | ⚠ **During.** Settle the key in a helper of its own. Do not add branches to `add_project_to_host_at_project_coordinate`. |
| `packages/tddy-daemon-rpc/docs/code-issues/oversized-file-work-queue-tools.md` | ⚠ **During.** The fetch settles through `queue_ports.rs`, which is not the recorded file. Add nothing to the recorded file. |
| `packages/tddy-worktree-service/docs/code-issues/oversized-file-service.md` | ⚠ **During.** Settle in `worktree_sync.rs` and its caller, not in `service.rs`. If the wiring must touch `service.rs`, ask first. |
| [2026-10-24-stream-create-project-and-add-to-host-clone-progress.md](../todo/2026-10-24-stream-create-project-and-add-to-host-clone-progress.md) | — Unrelated. It covers progress, not the key. |

## Affected packages

- **`tddy-worktree-service`**
  - `worktree_sync.rs`: the fetch and push run with a `GitKeyGate` port. The crate owns the trait
    only.
  - `PullWorktree` and `PushWorktree` resolve the caller.
- **`tddy-daemon-rpc`**
  - `project/coordinate_handlers.rs`: the clone settles first.
  - `exec_tool/work_item_git_tools/git_work/queue_ports.rs`: the fetch.
- **`tddy-git`**
  - `remote.rs`: the batch-mode env helper is shared.
- **`tddy-daemon`**
  - Wiring: hand the asker and the lifetime to these services.

## Related documentation

- PRD: [2026-12-09-key-unlock-daemon-git-key-prd.md](./2026-12-09-key-unlock-daemon-git-key-prd.md)
- At wrap: `docs/ft/daemon/clone-ssh-passphrase.md` (Known limits rewritten).

## Responsibility

This PR owns **who is asked, and how long they wait, for each daemon-run git operation**, and the
readable failure when nobody can be asked.

Owned surface:

- `tddy-worktree-service`:
  - `trait GitKeyGate: Send + Sync { async fn settle(&self, destination: &SshDestination, asking: KeyAsking) -> Result<(), String>; }`. The destination's options are the ones the git operation's ssh gets, from `daemon.yaml` `git.ssh_command` (n1, #1187).
  - `enum KeyAsking { Caller { operator: String, session_id: Option<String>, operation: KeyOperation, wait: PromptWait }, Nobody }`
- `tddy-daemon-rpc`:
  - `SettlingGitKeyGate`, the implementation backed by n1 over `OsUserShell`. It lives here, not in
    `tddy-worktree-service`, because `tddy-spawn` pulls in `tddy-coder`, and the trait crate must
    stay below it.
  - the coordinate clone and the queue fetch use `GitKeyGate`
- `tddy-git`:
  - `fn batch_mode_ssh_env() -> [(&str, &str); 2]`

## Boundaries

- Uses n1's loader, wait, context and operation **as they are**. It adds no `KeyOperation`
  variant. If one is missing, raise it with n1.
- Does not touch agent env (n4), target shells (n6, n7) or the inbox (n2).
- No new RPC fields: the caller is the request's existing `session_token`.

## Placement

**Streak:** `#key-unlock` — n5 of 7
**Unit:** stack `agent-key-loader` — position 4 of 6 (n1 · n2 · n4 · **n5** · n6 · n7)
**Base:** `feature/key-unlock/agent-git-key` (n4)
**Why stacked:** it calls n1's loader for real.

**Flattening cost:** n5 does not depend on n2 or n4. It sits above them only because `gh stack`
needs a line.

## Dependencies

What each node this PR depends on delivers that this PR consumes. These surfaces are **theirs to
create**; implementing one here collides with the PR that owns it.

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| `n1` agent-key-loader | `settle_key_for_ssh_host`, `OsUserShell`, `KeyPrompting`, `PromptWait`, `PromptContext`, `KeyOperation`, `KeyLifetime`, `KeyLoading`, `SshDestination`, `OperatorPassphrase` | `SettlingGitKeyGate` calls them | change any of them |

## Draft PR contract

The contract commit publishes the following. Each body is `// TODO(daemon-git-key): implement`.

- **`tddy-worktree-service` (`git_key_gate.rs`):**
  - `enum KeyAsking { Caller { operator, session_id, operation, wait }, Nobody }`
  - `trait GitKeyGate { async fn settle(&self, os_user, destination: &SshDestination, asking) -> Result<(), String> }`.
    Pass 2 added `os_user`, because the gate runs `ssh -G` and `ssh-add` as the operation's user.
  - `settle_the_remote_key(gate, worktree, remote, os_user, asking)`
  - `WorktreeServiceImpl::with_git_key_gate`, in `service/host.rs`. The field itself is the one
    addition to the recorded oversized `service.rs`, which the operator allowed on 2026-12-09.
- **`tddy-session-lifecycle`:** `DaemonSessionHost::with_git_key_gate` and `git_key_gate()`, in
  `svc_git_key_gate_wiring.rs`. `ProjectRpcHandler::from_host` reads the gate from there, which
  is how a test injects it.
- **`tddy-daemon-rpc` (`git_key_gate.rs`):** `SettlingGitKeyGate { backend, agent_socket_for, asker, loading }`.
- **`tddy-git`:** `batch_mode_ssh_command(configured: Option<&str>) -> String`. It replaces pass
  1's `batch_mode_ssh_env()`, because the configured `git.ssh_command` has to keep its options.
- **The failing tests** listed below.

## Green wave

**Wave:** 2 of 3
**Greenable independently:** no — needs n1's loader behaviour.
**Concurrent with:** n4, n6, once n1 is green.
**Blocks:** nothing.

    n1 → n2      n1 ⇒ n4, n5, n6, n7      n2 ⇒ n4, n7      n4 ⇒ n7      (n3: standalone)

## Scope

- [ ] Settle before `PushWorktree`, `PullWorktree` and the sync fetch, asking the caller with
      `Push` or `Fetch` and the mid-session wait.
- [ ] Settle before the coordinate clone, asking the caller with `AddProject` and the at-start
      wait. The clone then runs in batch mode.
- [ ] Settle before the queue fetch: the owner of the agent's session, or `Nobody`.
- [ ] `Nobody` fails readably: the key, the host, and `ssh-add <key>`, or unlock it from a session.
- [ ] Rewrite the doc's Known limits.

## Technical changes

### State A

`git fetch`, `git push` and `git clone` run with the daemon's or the OS user's ssh. They pass no
askpass and set no `BatchMode`, except where `daemon.yaml git.ssh_command` adds `BatchMode=yes`.

### State B

Each operation first calls `GitKeyGate::settle(host, asking)`. Git then runs with
`batch_mode_ssh_env()`.

## Acceptance tests

**Status (pass 2):** written and run red: 9 fail, and the 2 "never asks" pins pass. The operator approved them on 2026-12-09.

| Test | File | Validates |
|---|---|---|
| `push_worktree_asks_the_caller_with_push_and_the_mid_session_wait_then_pushes` | `packages/tddy-worktree-service/tests/worktree_key_gate_acceptance.rs` (real repos; SSH URL rewritten by a local `insteadOf`) | asked first: OS user, host, `Caller{Push, MidSession}`; push lands |
| `pull_worktree_asks_with_the_fetch_context` | same | `Fetch` |
| `a_refused_key_fails_the_push_with_the_gates_reason_before_git_pushes` | same | refusal; origin untouched |
| `a_remote_not_reached_over_ssh_never_asks` | same | fast path |
| `add_project_to_host_asks_the_caller_with_the_start_wait_before_it_clones` | `packages/tddy-daemon-rpc/tests/add_project_key_gate_acceptance.rs` | `AddProject`, `AtStart`, no session |
| `a_refused_key_fails_the_add_project_with_the_gates_reason_and_clones_nothing` | same | refusal |
| `a_local_remote_is_cloned_without_asking` | same | fast path |
| `a_fetch_with_nobody_to_ask_fails_naming_the_key_and_raises_no_prompt` | `packages/tddy-daemon-rpc/tests/settling_git_key_gate_acceptance.rs` (real ssh-keygen, ssh-agent) | `Nobody` |
| `a_caller_is_asked_with_the_operation_and_wait_and_the_key_is_loaded` | same | `Caller`, context, load |
| `the_queue_fetch_asks_the_agents_session_owner` | `packages/tddy-daemon-rpc/tests/work_item_git_tools_acceptance.rs` | `Caller{owner of main's session, Fetch, MidSession}` before git runs; the refusal is the tool's answer |
| `with_no_configured_command_git_runs_plain_ssh_in_batch_mode`, `a_configured_command_keeps_its_own_options_and_gains_batch_mode` | `packages/tddy-git/tests/batch_mode_ssh_command.rs` | batch mode |

**Added after pass 2's review:** `the_queue_fetch_asks_the_agents_session_owner`, in
`packages/tddy-daemon-rpc/tests/work_item_git_tools_acceptance.rs`. It drives `work_item_set_parents`
on a world whose project remote is an SSH URL that a local `insteadOf` rewrites to the bare
upstream, with a refusing gate installed on host-a
(`support::a_host_as_current_user_with_gh_and_key_gate_at`). It is red: today the fetch runs without
asking the gate.

## Decisions & trade-offs

**Operator decisions (2026-12-09):**
- every daemon-host git operation prompts
- a caller-initiated operation prompts its caller
- an operation with no session fails readably
- 120 s at start, 10 min mid-session

## Green notes (2026-12-10)

- All 22 operator-approved tests pass, plus the queue-fetch wiring test
  (`the_queue_fetch_asks_the_agents_session_owner`, driven through `work_item_set_parents`).
- The queue fetch turned out to be reached two ways: the engines' `fetch`
  (`work_item_propagate`, `work_queue_land`) and — newly wired — a fresh base fetch
  `set_parents` runs before its rebase (the same fetch the engines run; the rebase had relied on
  the last tracking-ref refresh). Both settle through `queue_ports.rs`'s
  `fetch_the_queue_remote`.
- `with_git_key_gate` moved from `service/host.rs` into the new `service/git_key_gate.rs`, per the
  operator's placement for the recorded oversized `service.rs`; `service.rs` carries only the
  field and the module declaration.
- `SettlingGitKeyGate` is built once in the composition root
  (`runtime/mount_host/git_key_gate.rs`) beside the askpass endpoint it asks through, shared by
  the worktree service, the session host and the queue fetch. This added `tddy-ssh-key` to
  `tddy-daemon`'s dependencies — the wiring the changeset's owned surface already names.
- The work-queue **tool-armed** schedule's fetch does not settle its key: the gate cannot reach
  `DaemonStackTools` without adding to the recorded oversized `work_queue_tools.rs`. Deferred
  with a TODO to `docs/dev/todo/2026-12-10-key-unlock-daemon-git-key-tool-armed-schedule-fetch-settles-nobody.md`;
  the RPC-armed schedules and every work-item git tool settle.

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
