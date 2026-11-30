# 2026-11-30 — Starting on a branch the host hasn't fetched fetches it first

**Type:** Bug Fix

`StartSession` with `work_on_selected_branch` used to fail with `git worktree add failed: fatal:
invalid reference: <branch>` whenever the branch had been pushed from another clone and this host's
checkout had never fetched it — both `WorkOnSelectedBranch` arms fetched only the integration base,
so neither a local branch nor `refs/remotes/<remote>/<branch>` existed for `git worktree add` to
resolve. The workaround (start on a scratch branch, `checkout -B` inside the agent) then left
`Changeset.branch` holding the scratch name, which made the work item record it and
`work_item_assign_pr` refuse the real PR.

Now a start on a selected branch always fetches that branch from the integration base's remote
first, before checking it out (`tddy_git::fetch_selected_branch_before_checkout`, called from both
arms in `tddy-session-worktree`). A failed fetch — an offline host, a deleted branch — is survived
only when the branch still resolves locally; a branch on neither the host nor the remote fails with
an error naming the failed fetch. No fallback to creating a branch. The integration base itself is
no longer fetched in these arms: the worktree is created from the branch, not from the base.

`Changeset.branch` records the selected (local) branch, so the work item records the real branch and
`work_item_assign_pr` accepts its PR without manual repair.

Acceptance: `packages/tddy-session-worktree/tests/unfetched_branch_start.rs` (6 tests — unfetched
checkout by local and `origin/`-prefixed name, changeset recording, chain-base path, offline host
with a locally known branch, and the unresolvable-branch error).
