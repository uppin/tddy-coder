# Changeset: starting on a branch the host hasn't fetched fetches it first

**Work item:** n25 · **Packages:** `tddy-session-worktree` (fix), `tddy-git` (helper, if needed)
**Status:** 🔴 red — 4 failing acceptance tests, no production change yet.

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

## State B (target)

1. Before looking for a worktree / adding one, the `WorkOnSelectedBranch` arm fetches the selected
   branch from the integration base's remote (`git fetch <remote> <branch>`, through
   `git_remote_command`: `GIT_TERMINAL_PROMPT=0`, null stdin, project SSH command).
2. A branch that is on neither the host nor the remote still fails, with an error naming the branch
   and remote — **no fallback** to creating a new branch.
3. `Changeset.branch` records the selected (local) branch, so the work item records the real branch
   and `work_item_assign_pr` accepts its PR without manual repair.

## Design notes / open questions

- Fetch the branch only when it is not already resolvable locally, or always? Recommend **always**
  (`git fetch` of one ref is cheap, and it also refreshes a stale tracking ref); a failed fetch
  when the ref already exists locally — offline host — should it be fatal? Recommend: fatal only
  when the ref is still unresolvable after the attempt. ❓ developer to confirm.
- Remote: derive from the integration base ref (`origin/master` → `origin`), matching
  `local_branch_name`'s `origin/` stripping.
- Both arms are near-duplicates (already recorded in `docs/code-issues/complexity-worktree-*`); the
  fix should go into one shared helper, not be pasted twice.
- n18's already-recorded scratch branch is data repair, not part of this change.

## Acceptance tests

`packages/tddy-session-worktree/tests/unfetched_branch_start_acceptance.rs` — fixture: a bare
`origin`, the host's clone, and a *second* clone that pushes the branch after the host last
fetched (precondition asserted: host has no `refs/remotes/origin/<branch>`).

| Test | Status |
|------|--------|
| `starting_on_a_branch_the_host_never_fetched_checks_it_out` | 🔴 |
| `starting_on_an_unfetched_branch_by_its_remote_tracking_name_checks_it_out` | 🔴 |
| `starting_on_an_unfetched_branch_records_that_branch_on_the_changeset` | 🔴 |
| `starting_on_an_unfetched_branch_with_a_chain_base_fetches_it` | 🔴 |

All four fail with the production error `fatal: invalid reference: fix/expired-sign-in-badge`.
