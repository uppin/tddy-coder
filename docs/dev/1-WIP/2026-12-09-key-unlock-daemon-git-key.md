# Changeset — daemon-run git asks its caller for a locked key

**Date:** 2026-12-09
**Status:** 🚧 In Progress
**Type:** Feature
**Complexity**: 4 — three crates (worktree-service, daemon-rpc, git), adapter seams (spawned git as the OS user), no proto change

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

- `GitKeyGate`, `KeyAsking` and `SettlingGitKeyGate` (body `// TODO(daemon-git-key): implement`).
- `batch_mode_ssh_env`.
- The constructor parameters that thread the gate into the three services.
- The failing tests below.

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

| Test | File | Validates |
|---|---|---|
| `push_worktree_with_a_locked_key_asks_the_caller_then_pushes` | `packages/tddy-worktree-service/tests/worktree_key_gate_acceptance.rs` | caller asked, `Push`, mid-session |
| `pull_worktree_asks_with_fetch_context` | same | `Fetch` |
| `a_usable_key_raises_no_prompt` | same | fast path |
| `a_cancelled_prompt_fails_the_push_at_once` | same | cancel |
| `add_project_to_host_asks_the_caller_with_the_start_wait_and_clones_in_batch_mode` | `packages/tddy-daemon-rpc/tests/add_project_key_gate_acceptance.rs` | `AddProject`, 120 s |
| `the_queue_fetch_asks_the_agents_session_owner` | `packages/tddy-daemon-rpc/tests/work_queue_fetch_key_gate_acceptance.rs` | owner |
| `a_fetch_with_nobody_to_ask_fails_naming_the_key_and_raises_no_prompt` | same | `Nobody` |

These run with an in-memory asker and a recording shell. One real-process case reuses the
`clone_askpass_acceptance` sshd rig for `PushWorktree`.

## Decisions & trade-offs

**Operator decisions (2026-12-09):**
- every daemon-host git operation prompts
- a caller-initiated operation prompts its caller
- an operation with no session fails readably
- 120 s at start, 10 min mid-session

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
