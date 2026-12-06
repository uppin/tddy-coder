# 2026-12-06 — A reused worktree is never recorded as the session's own

**Type:** Bug Fix

The reuse arms of `setup_worktree_for_session_with_integration_base` and
`setup_worktree_for_session_with_optional_chain_base` no longer write the existing worktree into
`Changeset.worktree`. They still record `repo_path` (where the session runs) and `branch`, and the
chain-base entrypoint still persists its effective and user chain refs — but a worktree the daemon
did not cut is never claimed as the session's own.

This restores the contract `records_its_own_worktree` (`tddy-session-activity`) documents: the
changeset gains `worktree` only when the daemon cut a worktree for the session. Before, a start
with `branch_worktree_intent = work_on_selected_branch` that reused the worktree the branch was
already checked out in recorded it as its own — so the teardown of that start (a cancelled or
deadline-overrun start's undo, a jailed checkout's teardown, a delete) ran `git worktree remove
--force` on a checkout holding uncommitted work the daemon never created, and destroyed it.

The deliberate sharing `work_on_selected_branch` stands unchanged: the session still runs in the
reused checkout, and the branch's worktree is still reused rather than cut a second time.
