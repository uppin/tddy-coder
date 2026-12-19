# 2026-12-19 — Work-queue pushes still run raw git

**Category:** Future enhancement
**Source:** #1262 (`#deaf-peer` 5/5), which routed the queue's two fetches through the bounded runner but left the pushes on raw `Command::new("git")`

#1262 routes `CommitFlow::fetch` and `git_ops::fetch_ref`
(`packages/tddy-work-queue/src/commit_flow.rs`, `packages/tddy-work-queue/src/git_ops.rs`)
through `tddy_git::remote_git_command` / `tddy_git::run_bounded_remote_git`
(batch-mode ssh, own session, null stdin, kill of the child's process group at the
`git.network_timeout_secs` bound). These two remote operations in the same file
still go through the local `run_git`:

- `packages/tddy-work-queue/src/git_ops.rs:91` — `force_push_with_lease`
  (`push --force-with-lease=<branch>:<expected_sha> <remote> <branch>`).
- `packages/tddy-work-queue/src/git_ops.rs:337` — `push_branch`
  (`push --quiet <remote> <branch>`).

Both inherit an ambient prompting ssh, have no timeout and no `setsid`: a hung push
or a passphrase prompt blocks the caller the same way #1262 fixed for the fetches.
(The remaining `run_git` callers in the file — `rebase`, `merge-base`, `status`,
`add`, `commit`, `write-tree`, `read-tree`, `merge`, `rev-parse`, `diff` — are
local-only and need no bound.)

**Why deferred:** out of #1262's Boundaries — the node re-routes the two fetches
only, and pushes carry their own lease-error shape plus the key-settling question
a push without a caller must answer (fail readably vs. ask).

Fix: build both pushes with `tddy_git::remote_git_command` and run them with
`tddy_git::run_bounded_remote_git`, keeping the `WorkflowError::WriteFailed`
shapes.
