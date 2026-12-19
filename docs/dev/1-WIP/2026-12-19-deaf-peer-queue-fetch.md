# Changeset: Work-queue fetches time out and never prompt

**Date**: 2026-12-19
**Status**: 🚧 In Progress
**Type**: Bug Fix
**Complexity**: 3 — one crate (tddy-work-queue) over a spawned-process seam; integration tests with a never-answering upload-pack
**Snapshot mode:** full

**PR:** [#1262](https://github.com/uppin/tddy-coder/pull/1262) · branch `feature/deaf-peer/queue-fetch` · base `feature/deaf-peer/git-runner` ([#1257](https://github.com/uppin/tddy-coder/pull/1257)) · stack `git-runner` 2/2

## Initial Discovery

See [`2026-12-19-deaf-peer-queue-fetch-initial-discovery.md`](./2026-12-19-deaf-peer-queue-fetch-initial-discovery.md).

## Prerequisites

- [2026-12-10-key-unlock-daemon-git-key-tool-armed-schedule-fetch-settles-nobody.md](../todo/2026-12-10-key-unlock-daemon-git-key-tool-armed-schedule-fetch-settles-nobody.md) — **reference**: with this node that path fails fast at the bound instead of hanging; the settle it lacks is still that entry's.
- `packages/tddy-work-queue/docs/code-issues/complexity-pull-base-pull-base-into-node-branch.md` — **reference**: `fetch_ref` is called from there; this node changes `fetch_ref`'s body only.

## Related documentation

- PRD: [`docs/ft/daemon/1-WIP/PRD-2026-12-19-deaf-peer-queue-fetch.md`](../../ft/daemon/1-WIP/PRD-2026-12-19-deaf-peer-queue-fetch.md)

## Responsibility

- `tddy-work-queue`: `CommitFlow::fetch` and `git_ops::fetch_ref` build their command with
  `tddy_git::remote_git_command` and run it with `tddy_git::run_bounded_remote_git`; their errors
  carry the runner's "no answer within N s — killed".

## Boundaries

- Does not implement or change the runner — it is **n1**'s.
- Does not add key settling to any queue path.
- Local-only git in the queue (`rev-parse`, `log`, `merge-base`) is unchanged.

## Placement

**Streak:** `#deaf-peer` — n5 of 5
**Unit:** stack `git-runner` — position 2 of 2 (n1 · **n5**)
**Base:** `feature/deaf-peer/git-runner` (n1)
**Snapshot mode:** full — the worktree builds Rust normally
**Why stacked:** compiles against n1's `remote_git_command` / `run_bounded_remote_git`, and its tests exercise the bound n1 implements.

## Dependencies

What each node this PR depends on delivers that this PR consumes. These surfaces are **theirs to
create**; implementing one here collides with the PR that owns it.

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| `n1` git-runner | `tddy_git::{remote_git_command, run_bounded_remote_git, set_git_network_timeout}` — batch mode, own session, kill at the bound | `CommitFlow::fetch` and `fetch_ref` build and run their fetch through them; tests set a short bound | change the runner, its defaults, or `remote.rs` |

## Draft PR contract

The first push publishes no new public surface (the node re-routes two existing functions) — only
the failing tests below, compiling against n1's published runner.

## Green wave

**Wave:** 2 of 2
**Greenable independently:** no — every test needs n1's runner to actually kill a never-answering fetch (`TODO(git-runner)` until n1 is green)
**Concurrent with:** none
**Blocks:** nothing

    n1 ⇒ n5      (n2, n3, n4: standalone)

## Scope

- [ ] `CommitFlow::fetch` through the bounded runner
- [ ] `git_ops::fetch_ref` through the bounded runner

## Technical changes

### State A

`CommitFlow::git_output` and `git_ops::run_git` run `Command::new("git").output()` with inherited
stdin, environment and tty.

### State B

The two fetches use `remote_git_command(dir, &GitRemoteSshEnv::ambient())` + `run_bounded_remote_git`.

### Delta

| Package | Change |
|---|---|
| tddy-work-queue | `commit_flow.rs` `fetch`; `git_ops.rs` `fetch_ref`; new `tests/bounded_queue_fetch.rs` |

## Acceptance tests

| Test | File | Validates |
|---|---|---|
| `a_commit_flow_fetch_from_a_remote_that_never_answers_fails_at_the_bound` | `packages/tddy-work-queue/tests/bounded_queue_fetch.rs` | bound + text |
| `a_single_ref_fetch_from_a_remote_that_never_answers_fails_at_the_bound` | same | bound |
| `queue_fetches_run_ssh_in_batch_mode` | same | batch mode |

## TODO

- [x] Record initial discovery (`2026-12-19-deaf-peer-queue-fetch-initial-discovery.md`)
- [x] Cross-check `packages/*/docs/code-issues/` and `docs/dev/todo/` for items this change touches (Step 2b)
- [x] Create/update PRD documentation
- [x] Create changeset (this document)
- [x] Create failing acceptance tests
- [x] Run acceptance tests (verify they fail)
- [x] USER REVIEW — acceptance tests
- [x] TDD Red — write failing unit/integration tests
- [ ] TDD Green — implement with quality code
- [ ] Update documentation with progress
- [ ] Run the touched packages' tests (`./test -p {package}` per package) — verify 100% pass
- [ ] Validate changes (/validate-changes)
- [ ] Validate tests (/validate-tests)
- [ ] Validate production readiness (/validate-prod-ready)
- [ ] Analyze code quality (/analyze-clean-code)
- [ ] Linting and formatting (`cargo clippy -p {package} -- -D warnings`, `cargo fmt`)
- [ ] USER REVIEW — scope developed, every gap approved: ready to wrap

## Decisions & trade-offs

- Split from n1 (operator 2026-12-19) so the primary-cause fix reviews on its own.

## Red state (contract commit)

Scoped local run, 2026-12-19, on #1257's contract tip. 6e approved by the operator's standing instruction ("finish the remaining ones with auto-approve", 2026-12-19). No new surface: this node consumes #1257's `tddy_git::{remote_git_command, run_bounded_remote_git, set_git_network_timeout}`.

| Test (`tddy-work-queue/tests/bounded_queue_fetch.rs`) | Red reason |
|---|---|
| `a_commit_flow_fetch_from_a_remote_that_never_answers_fails_at_the_bound` | still running at 30 s — `CommitFlow::fetch` is unbounded |
| `a_single_ref_fetch_from_a_remote_that_never_answers_fails_at_the_bound` | still running at 30 s — `fetch_ref` is unbounded |
| `queue_fetches_run_ssh_in_batch_mode` | `GIT_SSH_COMMAND` empty — the queue builds a bare `git` |

The two bound tests also need #1257 green: until then `set_git_network_timeout` is a no-op and `run_bounded_remote_git` unimplemented, so this node greens only after #1257 (wave 2). Run finished in 31 s; no upload-pack process left behind (FIFO released on drop). `cargo clippy -p tddy-work-queue --all-targets -- -D warnings` exit 0; `cargo fmt --all --check` clean.

## Green steps

1. Rebase onto #1257's green tip (`/green` does this first); confirm `tddy-git`'s bounded-runner tests pass there.
2. `commit_flow.rs` `CommitFlow::fetch`: build the command with `tddy_git::remote_git_command(&self.root, &GitRemoteSshEnv::default())` + `fetch origin --prune --quiet`, run it with `run_bounded_remote_git(cmd, "git fetch origin")`; map the error into `CommitFlowError`. → commit-flow + batch-mode tests pass.
3. `git_ops.rs` `fetch_ref`: the same with `fetch <remote> <ref>`; keep `run_git` for the local-only operations. → single-ref test passes.
4. Grep `tddy-work-queue/src` for any other `fetch`/`ls-remote`/`push` through raw `Command::new("git")`; route each the same way, or record a `docs/dev/todo/` item if out of scope.
5. Scoped gates: `./test -p tddy-work-queue`; push and read CI.
6. Wrap: `docs/ft/daemon/work-queue.md` (fetches bounded by `git.network_timeout_secs`, never prompt).

## Technical debt & production readiness

## Validation results
