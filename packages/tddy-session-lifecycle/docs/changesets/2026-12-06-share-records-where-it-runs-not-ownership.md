# 2026-12-06 — A shared worktree is recorded as where the session runs, not as its own

**Type:** Bug Fix

`start_session_work_on_selected_branch_shares_the_owning_sessions_worktree` now asserts the share
the way the fixed recording writes it: the second agent's `Changeset.repo_path` names the owning
session's worktree and `Changeset.worktree` is `None`. The share itself is unchanged —
`work_on_selected_branch` still places the second agent in the worktree the branch is already
checked out in — but the changeset no longer claims that checkout as the second agent's own, so no
teardown of the second agent (its start's undo, its close, its delete) force-removes the checkout
the owning session works in.
