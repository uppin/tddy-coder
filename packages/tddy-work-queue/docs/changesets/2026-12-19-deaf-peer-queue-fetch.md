# 2026-12-19 — Work-queue fetches time out and never prompt

**Type:** Bug fix
**PR:** [#1262](https://github.com/uppin/tddy-coder/pull/1262) (`#deaf-peer` 5/5,
stack `git-runner` 2/2; consumes #1257's bounded remote-git runner, changes nothing in it)

22 `git fetch origin --prune --quiet` processes from the queue's commit-flow reads
hung for hours on a locked SSH key: `CommitFlow::fetch` and `git_ops::fetch_ref`
built a bare `git` command with no prompt suppression, no batch mode and no bound.

- `CommitFlow::fetch` (`src/commit_flow.rs`) builds its
  `fetch origin --prune --quiet` with `tddy_git::remote_git_command` and runs it
  with `tddy_git::run_bounded_remote_git`; the failure carries the runner's
  "no answer within N s — killed" text through `CommitFlowError`.
- `git_ops::fetch_ref` (`src/git_ops.rs`) builds its
  `fetch --quiet <remote> <refspec>` the same way, keeping the
  `WorkflowError::WriteFailed` shape. `run_git` stays for the local-only
  operations (`rebase`, `merge-base`, `status`, `add`, `commit`, `write-tree`,
  `read-tree`, `merge`, `rev-parse`, `diff`).
- `push_branch` and `force_push_with_lease` stay raw git by plan — see
  `docs/dev/todo/2026-12-19-deaf-peer-queue-fetch-pushes-still-raw-git.md`.

Acceptance: `tests/bounded_queue_fetch.rs` (3) — a commit-flow fetch and a
single-ref fetch from a remote that never answers each fail at a 2 s bound, and
fetches run ssh with `-o BatchMode=yes`. The never-answering remote is a
`remote.origin.uploadpack` script blocking on a FIFO the fixture releases on
drop; no sleeps. See the cross-package entry
(../../../../../docs/dev/changesets/2026-12-19-deaf-peer-queue-fetch.md).

Validation at wrap: `./test -p tddy-work-queue` 192 passed / 0 failed;
`cargo clippy -p tddy-work-queue --all-targets -- -D warnings` clean;
`cargo fmt --all --check` clean. Both touched files under the 500-line budget
(`commit_flow.rs` 417, `git_ops.rs` 469 production lines).
