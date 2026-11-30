# Changeset: starting on a branch the host hasn't fetched fetches it first

**Work item:** n25 · **Packages:** `tddy-session-worktree` (fix), `tddy-git` (helper)
**Status:** 🟢 green — production change landed; acceptance tests pass locally.

## State A (today)

`StartSession` with `branch_worktree_intent = work_on_selected_branch` on a host whose checkout
has never fetched the branch (it was pushed from another clone) fails:
```
git worktree add failed: fatal: invalid reference: <branch>
```

Both `WorkOnSelectedBranch` arms in `packages/tddy-session-worktree/src/worktree.rs`
(`setup_worktree_for_session_with_integration_base` and
`setup_worktree_for_session_with_optional_chain_base`) fetch only the **integration base**
(`git fetch <remote> <base>`), then call `add_worktree_for_existing_branch`, which needs a local
branch or `refs/remotes/<remote>/<branch>`. Neither exists, so git refuses.

The one path that happens to work is the chain path with **no** chain base: default-base
resolution runs a whole `git fetch <remote>` first. RestoreSessionWorktree / project-home
(`with_integration_base`) and stack children with a chain base do not.

Knock-on (observed on n18): the operator's workaround — start from master on a scratch branch, then
`git fetch && checkout -B` inside the agent — leaves `Changeset.branch = "n18-green-scratch"`. The
work item takes its branch from the session, so `work_item_assign_pr #1080` is refused.

## State B (decided by the operator — resolves the open question below)

A start on a selected branch **always** tries to fetch that branch from the integration base's
remote first, before checking it out:

1. The `WorkOnSelectedBranch` arm runs `git fetch <remote> <branch>` (through
   `git_remote_command`: `GIT_TERMINAL_PROMPT=0`, null stdin, project SSH command) as its first —
   and only — remote call. The integration base itself is no longer fetched in this arm: the
   worktree is created from the branch, not from the base, so a failed base fetch would otherwise
   defeat the offline rule below.
2. When the fetch fails (for example offline), the start continues **only if the branch already
   resolves locally** (local branch or `refs/remotes/<remote>/<branch>`). It fails only when the
   branch is still unresolvable, and the error names the failed fetch.
3. A branch on neither the host nor the remote fails — **no fallback** to creating a new branch.
4. The fetch always runs, even for a locally known branch: it also refreshes a stale tracking ref,
   and a successful fetch opportunistically creates `refs/remotes/<remote>/<branch>`, which is what
   lets `git worktree add <path> <branch>` create the local tracking branch.
5. `Changeset.branch` records the selected (local) branch, so the work item records the real branch
   and `work_item_assign_pr` accepts its PR without manual repair.

The fetch lives in one shared helper, `tddy_git::fetch_selected_branch_before_checkout`, called
from both arms (the arms remain near-duplicates — already recorded in
`docs/code-issues/complexity-worktree-*`; this change does not restructure them).

## Acceptance tests

`packages/tddy-session-worktree/tests/unfetched_branch_start.rs` — fixture: a bare
`origin`, the host's clone, and a *second* clone that pushes the branch after the host last
fetched (precondition asserted: host has no `refs/remotes/origin/<branch>`).

| Test | Status |
|------|--------|
| `starting_on_a_branch_the_host_never_fetched_checks_it_out` | ✅ |
| `starting_on_an_unfetched_branch_by_its_remote_tracking_name_checks_it_out` | ✅ |
| `starting_on_an_unfetched_branch_records_that_branch_on_the_changeset` | ✅ |
| `starting_on_an_unfetched_branch_with_a_chain_base_fetches_it` | ✅ |
| `starting_on_a_locally_known_branch_survives_a_failed_fetch` | ✅ (offline rule) |
| `starting_on_a_branch_that_exists_nowhere_names_the_failed_fetch` | ✅ (error names the fetch) |
