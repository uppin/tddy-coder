# 2026-11-30 — Starting on an unfetched branch fetches it first

**Type:** Bug Fix

Both `WorkOnSelectedBranch` arms (`setup_worktree_for_session_with_integration_base` and
`setup_worktree_for_session_with_optional_chain_base`) now fetch the selected branch from the
integration base's remote **before** looking for an existing worktree or adding one, through the
shared `tddy_git::fetch_selected_branch_before_checkout`. A failed fetch (offline host, deleted
branch) is survived only when the branch already resolves locally; an unresolvable branch fails with
an error naming the failed fetch, and there is no fallback to creating a branch.

The integration base is no longer fetched inside these arms — the worktree is created from the
branch, not from the base, and a failed base fetch would have defeated the offline rule. The
NewBranchFromBase and no-intent paths are unchanged.

`Changeset.branch` records the selected (local) branch, so a work item started this way records the
real branch and `work_item_assign_pr` accepts its PR without manual repair.

Acceptance: `tests/unfetched_branch_start.rs` — starting on a branch the host never fetched checks
it out (by local name and by `origin/`-prefixed name), records it on the changeset, works through
the chain-base arm, survives a failed fetch when the branch is locally known, and fails naming the
fetch when the branch exists nowhere.
