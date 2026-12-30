# flat-t4 GT1: take git through the GitPlumbing port, drop the git re-export (#flat-t4 17)

**Type**: Refactor
**Complexity**: 4/5
**Snapshot mode:** full

## Responsibility

- `tddy-session-worktree` stops depending on the `tddy-git` implementation and drops `pub use tddy_git::*` (`src/worktree.rs`). The ~20 git functions it calls join the `GitPlumbing` port that #1572 creates in `tddy-git/api`; `GitCli` implements the extended port and the wiring passes it in.
- The ~10 deep crates that consumed git through the re-export are repointed to `tddy-git/api` (or keep taking the values they need from session-worktree's own surface where that is the real owner).

## Rows cut

P341 `tddy-session-worktree` -> `tddy-git`.

## Boundaries

- Classes: `tddy-session-worktree` and `tddy-git` are deep modules; injectors are wiring. New edges: callers -> `//packages/tddy-git/api` only.
- This change **adds no edge from a deep module to the implementation of another** and **adds no allowlist row**.
- Out of scope: P324 (`tddy-session-split` -> `tddy-git`), P134/P16 (interim `GitCli` construction, on the CZ checklist).

- Size: `tddy-session-worktree` measured at implementation; under the limit. Treatment: none.

## Prerequisites

- [2026-12-25 — flat-dependencies split order](../todo/2026-12-25-flat-dependencies-split-order.md) — considered: targets over 10,000 lines state treatment `none` in `## Boundaries`; their splits are separate planned work, not absorbed here. No entry is claimed or deleted by this node.


## Placement

**Streak:** `#flat-t4` — node 17 of the tranche planned 2026-12-29 (nodes 15-25)
**Unit:** standalone
**Base:** `master`
**Branch:** `feature/flat-t4/session-worktree-git-port`
**Snapshot mode:** full — the implementer worktree builds Rust normally
**Why standalone:** depends on no node of this tranche, and no node of this tranche depends on it (placement rule 2). Sequencing facts on already-open PRs outside the tranche are in `## Dependencies`; they order `/green`, they do not stack this branch.

## Dependencies

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| #1572 GH1 (open) | `tddy-git/api` with `GitPlumbing`, implemented by `GitCli` | extends the port with the functions session-worktree calls | re-decide GH1's port shape |
Sequencing fact (behaviour need): implementation starts only after #1572 lands — the port must exist first. This node is standalone (based on `master`); it is not stacked on #1572's branch.

## Draft PR contract

Pass 1 (this document, commit 1) publishes the plan. Pass 2 (commit 2, stacked on this branch) deletes the allowlist row files named in `## Rows cut`, so `//tools/flat-dependencies:guard_test` fails on exactly those edges until `/green` cuts them. The contract an executor compiles against is the guard failure plus the signatures named in `## Plan` — no stub code is published, and this PR must never merge before `/green` implements it. Labelled `ready-for-impl` when both commits are pushed.

## Green wave

**Wave:** 1 of 1 in this tranche
**Greenable independently:** yes — every test mounts this node's own crates or injects a double for the new port; no test needs another tranche node's behaviour
**Concurrent with:** every other node of nodes 15-25 (each touches a different target api; shared manifest lines are neighbouring-line conflicts resolved by whoever lands second)
**Blocks:** nothing in this tranche

## Plan

1. List every `tddy_git::` call in `packages/tddy-session-worktree/src` (`worktree.rs` re-export, `base_sync.rs` `count_divergence`, `persisted_integration_base.rs`, `changeset` helpers) and every external `tddy_session_worktree::<git item>` use in the repo.
2. Extend `GitPlumbing` in `tddy-git/api` with those functions (grouped signatures, parameter structs where a signature would pass seven parameters); implement on `GitCli`.
3. Thread `&dyn GitPlumbing` (or the value the local pattern uses) into session-worktree's entry points from its callers' wiring.
4. Delete `pub use tddy_git::*`; repoint each former re-export consumer to `tddy-git/api` or to the session-worktree surface that owns the item.
5. Tests: session-worktree unit tests take a recording/fake plumbing; suites needing real git move to `whole/wiring-tests`.
6. Delete the row file (pass 2). Guard, scoped builds, `tddy-session-worktree` tests.

## Decisions

- Extending `GitPlumbing` beats a second port: one git port for the repo, per #1572's GT1 text.

- The `GitPlumbing` trait and its two values live in `tddy-git/contract`; `tddy-git/api` offers them on. A library for tests may name only libraries and contracts, so the port's double (`tddy-git/testing`) cannot name the interface. Alternatives: one double per consumer crate (the same forty methods copied), or a guard rule change (a policy decision, not this PR's).
- `tddy-coder` takes git from its binaries as `RunGit { program, plumbing }` (`tddy-coder-cli`, `tddy-demo` pass `GitCli`), so the deep crate names the interface only.
- Suites that run real git moved to wiring parts: `tddy-projects/whole/wiring-tests` (new), `tddy-telegram-control/whole/wiring-tests`, `tddy-coder-cli/tests`.
- A race on master surfaced by this PR's CI is fixed here: a session whose tmux client ended while its agent lived was listed unreachable until the detach watcher's first probe. The watcher now starts it live when the classifying probe found the agent alive.
- Draft PRs for this tranche are labelled `ready-for-impl` so an executor session can pick a node up with `/green` (which rebases onto its base and checks `## Dependencies` first).
- One borderline call, recorded for the orchestrator to overrule: the tranche stays standalone-per-node (the pattern nodes 1-14 landed with) rather than registering a `gh stack`, because no node consumes another tranche node's surface.

## Executor status (2026-12-29, implemented on top of #1572; validation pending CI)

**Plan steps 2–6 implemented; not wrapped.** The branch was rebased by hand onto
`origin/master` `255b1bbfa` (#1581; #1572 merged at `c620353e5`), so the
`GitPlumbing` port exists. Local checks only (no Bazel/cargo build or test, per the
executor brief): `rustfmt --edition 2021 --check` clean on every changed `.rs`,
`git diff --check` clean, `./dev bun scripts/cargo-lock.ts` clean, BUILD duplicate
scan (per-list duplicates and `deps`∩`dev_deps`) clean, `tomllib` parse of every
changed manifest clean. Scoped Bazel builds/tests and the guard are CI's to run —
`#forcebuild` withheld for the orchestrator to stagger — so `/pr-wrap` is NOT done
and this WIP file stays until CI is green.

What landed:

- `tddy-git/api`: `GitPlumbing` extended with the fetch/resolve/push/worktree/branch
  methods session-worktree called (implemented on `GitCli` over the existing free
  functions); the pure rules (`local_branch_name`, the two validators, `slugify`,
  `worktree_dir`, `is_home_checkout`, `home_checkout_session_id`, the
  `FALLBACK`/`DOCUMENTED` consts) and the value types (`GitRemoteSshEnv`,
  `WorktreeInfo`) moved into the interface, re-exported by the implementation so
  every `tddy_git::` path still resolves. New part `tddy-git/testing`
  (`NoGitPlumbing`, the double for suites whose workflows never reach git).
- `tddy-session-worktree`: `pub use tddy_git::*` deleted; entry points take
  `&dyn GitPlumbing` (the off-worker takes `Arc<dyn GitPlumbing>`); `BUILD`/`Cargo`
  now name `//packages/tddy-git/api:api` only, which cuts row P341 (the row file
  was already deleted in pass 2). Real-git suites moved to
  `whole/wiring-tests` (new part, with the two in-crate test modules recreated
  there); the crate keeps `fs_port` and the spawn guard.
- Consumers repointed: `tddy-core` facade paths for git items removed with the
  re-export; daemon-rpc (through its `git_plumbing()`), agent-launch, session-split,
  telegram-control (spawn/pickers; its real-git suites moved to a new
  `whole/wiring-tests` part), projects (registry trait + free fns take the port),
  worktree-service (port injected beside `git`), workflow-recipes
  (recipes/hooks carry the port; `bugfix_reproduce_worktree` moved to a new
  `whole/wiring-tests` part), session-files, daemon/desktop (`set_git_*` now named
  at `tddy_git::`), and the integration rig. No behaviour change, no new fallback,
  no new allowlist row.

Historical record of the blocked round follows.

**Blocked — no `.rs` changed.** Every code clause of `## Plan` steps 2–5 needs the
`GitPlumbing` port to exist first, and it does not exist on this PR's base:

- `origin/master` (`0211b7170`) has no `packages/tddy-git/api/` at all
  (`git ls-tree origin/master -- packages/tddy-git/` lists only `src/`, no `api/`).
- The port exists only on #1572's unmerged head `788742dfb`
  (`feature/flat-t4/git-github-api`, PR state `OPEN`, `mergedAt: null`,
  `git merge-base --is-ancestor 788742dfb origin/master` fails): there
  `packages/tddy-git/api/plumbing.rs` defines `pub trait GitPlumbing` with 5 methods
  (`detect_default_remote_name`, `worktree_path_for_branch`, `checked_out_branch_name`,
  `run_remote_git`, `count_divergence`), implemented by `GitCli` in
  `packages/tddy-git/src/plumbing.rs`.
- Inventing the api here would re-decide #1572's port shape (forbidden by
  `## Boundaries`: "re-decide GH1's port shape") and diverge from the 5-method trait
  above. Repointing consumers at `tddy_git::*` directly would keep deep→deep edges,
  need new allowlist rows (forbidden: "adds no allowlist row"), and still leave
  row P341's guard red. Dropping `pub use tddy_git::*` alone breaks the crate-root
  re-exports and every external consumer listed below. So the only independent
  clause done here is Plan step 1, the call-site inventory; steps 2–6 stay for the
  executor that runs after #1572 lands.

### Call-site inventory (Plan step 1, verified on this branch's tip `d451c30e4`)

Internal to `tddy-session-worktree` (all resolve through `src/worktree.rs:11`
`pub use tddy_git::*;` unless noted):

- `src/worktree.rs` — own `setup_worktree_for_session*` family calls, unqualified:
  `validate_integration_base_ref`, `validate_chain_pr_integration_base_ref`,
  `fetch_ref_for_workflow_with_ssh_env`, `fetch_selected_branch_before_checkout_with_ssh_env`,
  `fetch_integration_base_with_ssh_env`, `fetch_chain_pr_integration_base_with_ssh_env`,
  `fetch_integration_base` (tests), `create_worktree_with_retry`, `local_branch_name`,
  `slugify_for_branch`, `resolve_default_integration_base_ref_with_ssh_env`, and the
  type `GitRemoteSshEnv`.
- `src/lib.rs:29-50` — crate-root re-export of ~35 git items from `worktree::`
  (e.g. `create_worktree_on`, `detect_default_remote_name`, the `fetch_*` family,
  `list_worktrees`, `list_recent_remote_branches*`, `local_branch_name*`,
  `push_new_branch_to_*`, `remove_worktree_on`, the `resolve_default_integration_base_ref*`
  family, `set_git_network_timeout`, `set_git_ssh_command`, `worktree_dir`,
  `worktree_path_for_branch`, `GitRemoteSshEnv`, `WorktreeInfo`,
  `FALLBACK_DEFAULT_INTEGRATION_BASE_REF`); `tddy-core` re-exports this crate whole
  (`packages/tddy-core/src/lib.rs:13`), so each also resolves as `tddy_core::worktree::*`.
- `src/base_sync.rs:190` — `pub use tddy_git::count_divergence;` (direct, not via the
  glob); `src/base_sync.rs:30` takes `detect_default_remote_name` and
  `local_branch_name_for_remote` from `crate::worktree`.
- `src/persisted_integration_base.rs:4` — direct
  `use tddy_git::{resolve_default_integration_base_ref_with_ssh_env, GitRemoteSshEnv};`.
- `src/session_chain.rs:13` — `use crate::worktree::{detect_default_remote_name, validate_chain_pr_integration_base_ref};`.
- `tests/chain_base_off_worker.rs:146` — direct `tddy_git::set_git_network_timeout`.

External consumers of git items through the re-export (via `tddy_core::worktree::`,
which is this crate re-exported whole; each must be repointed to `tddy-git/api` or
kept on the session-worktree surface that owns the item, per Plan step 4):

- `packages/tddy-integration-tests/tests/worktree_acceptance.rs:524,543,559,571` —
  `first_free_suffixed_branch_name`, `worktree_dir` (git items).
- `packages/tddy-agent-launch/src/svc_pr_status_for_caller.rs:334` —
  `first_free_suffixed_branch_name`; `src/hooks_and_urls.rs:32` —
  `local_branch_name_for_remote`; `src/cli_session_worktree.rs:483-506` —
  `RemoteBranch`, `RemoteWorktreeRequest`, `remote_worktree_setup_budget` (git items).
- `packages/tddy-telegram-control/src/telegram_session_control/workflow_spawn.rs:490` —
  `first_free_suffixed_branch_name`.
- `packages/tddy-session-split/src/service_util.rs:615-617` —
  `detect_default_remote_name`, `push_new_branch_to_remote_with_ssh_env`.
- `packages/tddy-daemon-rpc/src/work_queue/branch_legs.rs:71` —
  `worktree_path_for_branch`; `pull_base_rpc.rs:130` and `branch_reads.rs:202` —
  `remote_branch_ref_sha`; `guards.rs:63-64` — `local_branch_name_for_remote`.
- `packages/tddy-projects/src/project_storage/git_refs.rs:28` —
  `detect_default_remote_name`.
- Own-surface items that stay (not git): the `setup_worktree_for_session*` family
  (`tddy-core/tests/core_facade_paths.rs:25`; this crate's own `tests/`, e.g.
  `worktree_resume_reuse.rs:10`). Git items named through `worktree::` in this
  crate's own tests move with the rest: `remote_branch_ref_sha`
  (`tests/remote_branch_ref_acceptance.rs:19`), `local_branch_name`
  (`tests/resume_selected_branch_acceptance.rs:13`).

Dependency wiring that Plan steps 3–4 must change once the port exists:
`packages/tddy-session-worktree/Cargo.toml:17` (`tddy-git = { path = "../tddy-git" }`)
and `packages/tddy-session-worktree/BUILD.bazel:9` (`//packages/tddy-git`).

Unblock: land #1572, rebase this branch onto the new `master`, then run Plan
steps 2–6. Of the 5 port methods #1572 already defines, this crate needs at least
`detect_default_remote_name`, `worktree_path_for_branch` and `count_divergence`;
the remaining ~17 git functions above are the extension Plan step 2 adds.

## TODO

- [x] Record initial discovery (companion file)
- [x] Create changeset (this file)
- [x] Pass 2: delete the row files in `## Rows cut` (stacked contract commit)
- [x] Plan step 1: call-site inventory (see `## Executor status` above)
- [x] `/green`: implement per `## Plan` steps 2–6 (see `## Executor status`) — guard green and scoped builds + tests still to be quoted from CI (`#forcebuild` withheld for staggering)
- [ ] `/validate-changes`, then `/pr-wrap` (wrap docs, correct the title, ready the PR)
