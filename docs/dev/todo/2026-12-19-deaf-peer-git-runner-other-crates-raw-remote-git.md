# 2026-12-19 — Other crates' remote git still bypasses the bounded runner

**Category:** Future enhancement
**Source:** #1257 (`#deaf-peer` 1/5), which bounded every remote operation in `tddy-git` but left these callers on raw `Command::new("git")`

#1257 routes every `tddy-git` remote operation through `remote_git_command` /
`run_bounded_remote_git` (batch-mode ssh on every path, own session, null stdin,
`GIT_TERMINAL_PROMPT=0`, kill of the child's process group at the
`git.network_timeout_secs` bound, default 300 s). These crates spawn git themselves
and get none of that:

- `packages/tddy-worktree-service/src/worktree_sync.rs:105` — `run_git` backs
  `fetch_upstream` (`fetch --quiet <remote>`, line 197) and `push_branch` (line 248).
  Sets `GIT_TERMINAL_PROMPT=0` but inherits an ambient prompting ssh, has no timeout
  and no `setsid`: a hung fetch or a passphrase prompt blocks the caller the same way
  #1257 fixed in `tddy-git`.
- `packages/tddy-worktree-service/src/session_git_ops/run.rs:156,158` — `run_push`
  (`push --force-with-lease` / `push`) over `Command::new("git")` (line 80).
- `packages/tddy-session-sync/src/mirror.rs:258` — `Mirror::git` spawns
  `Command::new("git")` in the mirror; a fetch through it is unbounded.
- `packages/tddy-workflow-recipes/src/merge_pr/git_ops.rs:26,68` — `run_git` backs
  `sync_feature_with_origin_main` (`fetch <remote>`); no prompt guard at all
  (no `GIT_TERMINAL_PROMPT=0`).

**Why deferred:** each caller needs its own answer to where the bound and the ssh
environment come from — `worktree_sync` and `session_git_ops` run beside an active
agent with per-session key material, `mirror` runs inside session sync, and
`merge_pr` recipes run wherever the recipe host runs. Routing them through
`tddy-git` also means taking a dependency several of them do not have today.

Fix per caller: replace the raw spawn with `tddy_git::run_bounded_remote_git`
(or the `GitRemoteSshEnv`-settled equivalent once the caller's key story is known),
keeping the caller's error shape.
