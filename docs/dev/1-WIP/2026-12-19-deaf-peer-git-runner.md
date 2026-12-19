# Changeset: Daemon git network operations run off the async workers, time out and never prompt

**Date**: 2026-12-19
**Status**: 🚧 In Progress
**Type**: Bug Fix
**Complexity**: 4 — six crates (tddy-git, tddy-daemon-kernel, tddy-core re-export, tddy-session-worktree, tddy-daemon-rpc, tddy-agent-launch) + daemon/desktop wiring; a spawned-process seam with kill-on-timeout and session detachment
**Snapshot mode:** full
**PR:** [#1257](https://github.com/uppin/tddy-coder/pull/1257) · branch `feature/deaf-peer/git-runner` · base `master`

## Initial Discovery

See [`2026-12-19-deaf-peer-git-runner-initial-discovery.md`](./2026-12-19-deaf-peer-git-runner-initial-discovery.md).

## Prerequisites

- [2026-10-17-daemon-git-over-ssh-beyond-the-clone-cannot-ask-for-a-passphrase.md](../todo/2026-10-17-daemon-git-over-ssh-beyond-the-clone-cannot-ask-for-a-passphrase.md) — **reference**: key settling is #1193's; this node bounds the operation and forbids the tty, it does not add a prompt.
- [2026-12-10-key-unlock-daemon-git-key-tool-armed-schedule-fetch-settles-nobody.md](../todo/2026-12-10-key-unlock-daemon-git-key-tool-armed-schedule-fetch-settles-nobody.md) — **reference**: that queue fetch is n5's.
- `packages/tddy-git/src/remote.rs` is **953 lines** with no code-issue record — this node adds the runner in a **new module** and only re-routes the existing functions' `.output()` calls (net growth ≤ 10 lines); the oversize is recorded at wrap.
- `packages/tddy-session-worktree/src/session_chain.rs` is 543 lines — the async wrapper goes in a new module, not here.

## Related documentation

- PRD: [`docs/ft/daemon/1-WIP/PRD-2026-12-19-deaf-peer-git-runner.md`](../../ft/daemon/1-WIP/PRD-2026-12-19-deaf-peer-git-runner.md)

## Responsibility

- `tddy-git`: the **bounded remote-git runner** (new module `remote_process.rs`) — `remote_git_command`,
  `run_bounded_remote_git`, `set_git_network_timeout`, `git_network_timeout`,
  `DEFAULT_GIT_NETWORK_TIMEOUT` (300 s). Batch-mode ssh on **every** path (ambient included),
  `setsid` in `pre_exec` (adds `libc = "0.2"` to tddy-git — operator-approved 2026-12-19), stdin
  null, `GIT_TERMINAL_PROMPT=0`, kill of the child's process group at the bound. Every remote
  operation in `remote.rs` (fetches, pushes, `resolve_default_integration_base_ref*`) goes through it.
- `tddy-daemon-kernel`: `GitConfig::network_timeout_secs` + `GitConfig::network_timeout()`.
- `tddy-daemon` / `tddy-desktop`: startup calls `tddy_core::set_git_network_timeout` beside `set_git_ssh_command`.
- `tddy-session-worktree`: `resolve_chain_base_ref_off_worker` (async, `spawn_blocking`) in a new module.
- `tddy-daemon-rpc` (`ResolveWorkItemBase`, `work_queue/branch_reads.rs`) and `tddy-agent-launch`
  (`svc_pr_status_for_caller.rs` local route) call the async wrapper instead of the blocking function.

## Boundaries

- Does **not** touch the work-queue's own git (`CommitFlow::fetch`, `git_ops::fetch_ref`) — that is **n5**.
- Does not touch other crates' raw `git fetch` (`tddy-worktree-service`, `tddy-session-sync`,
  `tddy-workflow-recipes`) — recorded as a TODO at wrap.
- Does not add or change any passphrase prompt; does not change key settling.
- Does not change `PeerForwards` / the serve loop (n2).

## Placement

**Streak:** `#deaf-peer` — n1 of 5
**Unit:** stack `git-runner` — position 1 of 2 (**n1** · n5)
**Base:** `master`
**Snapshot mode:** full — the worktree builds Rust normally
**Why stacked:** n5 compiles against `remote_git_command` / `run_bounded_remote_git` and its tests exercise the bound.

## Dependencies

None — this node depends on no other node of the streak.

## Draft PR contract

The first push of this PR publishes:

- `tddy_git::remote_process::{remote_git_command, run_bounded_remote_git, set_git_network_timeout, git_network_timeout, DEFAULT_GIT_NETWORK_TIMEOUT}` (re-exported at the crate root and through `tddy_core`), bodies `TODO(git-runner)`.
- `GitConfig::network_timeout_secs` / `network_timeout()`.
- `tddy_session_worktree::resolve_chain_base_ref_off_worker`, body `TODO(git-runner)`.
- The failing tests below.

## Green wave

**Wave:** 1 of 2
**Greenable independently:** yes — its tests use a local repository whose `remote.origin.uploadpack` is a script that never answers; no other node is involved
**Concurrent with:** n2, n3, n4
**Blocks:** n5 — #deaf-peer 5/5 (its queue-fetch tests need the runner's bound to actually kill a hung fetch)

The streak's real dependency edges (behaviour needs marked `⇒`):

    n1 ⇒ n5      (n2, n3, n4: standalone)

## Scope

- [ ] Bounded runner: batch-mode ssh everywhere, own session, null stdin, kill at the bound
- [ ] Every `tddy-git` remote operation routed through it
- [ ] `git.network_timeout_secs` (default 300) wired at daemon and desktop startup
- [ ] `ResolveWorkItemBase` and the start path's local stack-parent resolution run on the blocking pool

## Technical changes

### State A

`git_remote_command` (`remote.rs:92`) sets `GIT_TERMINAL_PROMPT=0` and null stdin; batch mode only
with a settled agent socket. Every remote op ends in a blocking `.output()` with no bound.
`resolve_chain_base_ref` → `resolve_default_integration_base_ref` (ambient) is called inline from
async handlers.

### State B

One runner owns spawn → bounded wait → kill. Ambient env gets `batch_mode_ssh_command(configured)`
too. The async handlers await `resolve_chain_base_ref_off_worker`.

### Delta

| Package | Change |
|---|---|
| tddy-git | new `remote_process.rs`; `remote.rs` call sites use it; `libc` dep |
| tddy-daemon-kernel | `GitConfig::network_timeout_secs` |
| tddy-core | re-export `set_git_network_timeout` |
| tddy-daemon, tddy-desktop | startup wiring (one line each) |
| tddy-session-worktree | new `chain_base_off_worker.rs` |
| tddy-daemon-rpc, tddy-agent-launch | await the async wrapper |

## Acceptance tests

| Test | File | Validates |
|---|---|---|
| `a_fetch_from_a_remote_that_never_answers_is_killed_at_the_bound_and_says_so` | `packages/tddy-git/tests/bounded_remote_git.rs` | bound + kill + error text |
| `a_remote_git_child_runs_in_a_session_of_its_own` | same | `setsid`: no controlling terminal |
| `an_unsettled_remote_git_runs_ssh_in_batch_mode` | same | ambient path gets `BatchMode=yes` |
| `a_git_section_without_a_network_timeout_bounds_remote_git_at_300_s` / `the_network_timeout_is_read_from_daemon_yaml` | `packages/tddy-daemon-kernel/src/config/sections.rs` (unit) | config surface |
| `resolving_a_chain_base_off_the_worker_leaves_the_runtime_free_while_its_fetch_waits` | `packages/tddy-session-worktree/tests/chain_base_off_worker.rs` | no async worker blocked |

## TODO

- [x] Record initial discovery (`2026-12-19-deaf-peer-git-runner-initial-discovery.md`)
- [x] Cross-check `packages/*/docs/code-issues/` and `docs/dev/todo/` for items this change touches (Step 2b)
- [x] Create/update PRD documentation
- [x] Create changeset (this document)
- [x] Create failing acceptance tests
- [x] Run acceptance tests (verify they fail)
- [x] USER REVIEW — acceptance tests
- [x] TDD Red — write failing unit/integration tests
- [x] TDD Green — implement with quality code
- [ ] Update documentation with progress
- [x] Run the touched packages' tests (`./test -p {package}` per package) — verify 100% pass
- [ ] Validate changes (/validate-changes)
- [ ] Validate tests (/validate-tests)
- [ ] Validate production readiness (/validate-prod-ready)
- [ ] Analyze code quality (/analyze-clean-code)
- [x] Linting and formatting (`cargo clippy -p {package} -- -D warnings`, `cargo fmt`)
- [ ] USER REVIEW — scope developed, every gap approved: ready to wrap

## Decisions & trade-offs

- **Two nodes, not one** (operator 2026-12-19): the work-queue's fetches are n5, stacked here.
- **`libc` in tddy-git** (operator 2026-12-19): `setsid` removes the controlling terminal for ssh and any other prompter; `process_group(0)` alone would leave `/dev/tty` openable.
- **Configurable bound, default 300 s** (operator 2026-12-19): large repositories over slow links.
- **Batch mode on every path**, CLI included: no tddy process can host a terminal prompt (the TUI owns the screen).

## Red state (contract commit)

Scoped local run, 2026-12-19 (`./dev cargo test -p <pkg> --test <file>`), all failing for this node's own `TODO(git-runner)`:

| Test | Red reason |
|---|---|
| `bounded_remote_git::a_fetch_from_a_remote_that_never_answers_is_killed_at_the_bound_and_says_so` | fetch still running at 30 s (nothing bounds it) |
| `bounded_remote_git::a_remote_git_child_runs_in_a_session_of_its_own` | upload-pack shares the test's process group |
| `bounded_remote_git::an_unsettled_remote_git_runs_ssh_in_batch_mode` | `GIT_SSH_COMMAND` empty on the ambient path |
| `git_network_timeout_config_unit::*` (3) | `DaemonConfig::git_network_timeout` unimplemented |
| `chain_base_off_worker::resolving_a_chain_base_off_the_worker_leaves_the_runtime_free_while_its_fetch_waits` | `resolve_chain_base_ref_off_worker` unimplemented |

`cargo clippy -p tddy-git -p tddy-session-worktree -p tddy-daemon-kernel --all-targets -- -D warnings` clean; `cargo fmt --all --check` clean.
The fixtures release any upload-pack they leave blocked (FIFO opened read-write on drop) — no test sleeps.

## Green steps

1. `remote.rs` `git_remote_command`: the ambient branch sets `GIT_SSH_COMMAND` to `batch_mode_ssh_command(configured)` too (one helper for both branches).
2. `remote_process.rs`: `set_git_network_timeout` / `git_network_timeout` over the `OnceLock` (default `DEFAULT_GIT_NETWORK_TIMEOUT`).
3. `run_bounded_remote_git_within`: `pre_exec(libc::setsid)`, null stdin, piped stdout/stderr drained on reader threads, wait with a deadline (a waiter thread + `recv_timeout`, no polling sleep), on expiry `libc::kill(-pid, SIGKILL)` then reap; error `"{what}: no answer within {N} s — killed"`. → tests 1–3 pass.
4. Route every remote op in `remote.rs` (`fetch_*`, `push_*`, `resolve_default_integration_base_ref_with_remote_and_ssh_env`) from `.output()` to `run_bounded_remote_git(cmd, "git fetch <remote> …")` — keep `remote.rs` net growth ≤ 10 lines.
5. `DaemonConfig::git_network_timeout` (`git.network_timeout_secs`, `.max(1)`, default 300). → config tests pass.
6. Startup: `tddy_core::set_git_network_timeout(config.git_network_timeout())` beside `set_git_ssh_command` in `packages/tddy-daemon/src/main.rs` and `packages/tddy-desktop/src-tauri/src/lib.rs`.
7. `resolve_chain_base_ref_off_worker`: `tokio::task::spawn_blocking(move || resolve_chain_base_ref(...))`, a `JoinError` becomes `"the chain-base resolution failed to finish: {e}"`. → test 5 passes.
8. Call sites: `ResolveWorkItemBase` (`tddy-daemon-rpc/src/work_queue/branch_reads.rs`) and the local route of `resolve_chain_base_ref_status` (`tddy-agent-launch/src/svc_pr_status_for_caller.rs`) await the wrapper.
9. Scoped gates: `./test -p tddy-git -p tddy-session-worktree -p tddy-daemon-kernel`, then compile-check `tddy-daemon-rpc` and `tddy-agent-launch` (`cargo check --all-targets`); push and read CI for the rest.
10. Wrap: record `remote.rs` (953 lines) as an oversized-file code issue; TODO for other crates' raw `git fetch` (`tddy-worktree-service`, `tddy-session-sync`, `tddy-workflow-recipes`).

## Technical debt & production readiness

## Validation results
