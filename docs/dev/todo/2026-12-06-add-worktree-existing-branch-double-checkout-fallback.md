# 2026-12-06 — `add_worktree_for_existing_branch` can double-checkout a branch the primary holds

**Category:** Future enhancement

When `work_on_selected_branch` finds no worktree for the branch, `add_worktree_for_existing_branch`
(`tddy-git/src/worktree.rs`) falls back to `git worktree add --detach` plus
`git switch --ignore-other-worktrees <branch>` when the direct add is refused because the branch
is already checked out. That puts the branch into a second worktree beside the one that holds it —
typically the project's primary checkout — so two checkouts share one branch ref.

The primary-checkout claim refusal (`tddy-worktree-service::primary_checkout_claim`) guards the
case where a live session holds the primary checkout. What remains: the primary holding the branch
with no live session, where the start silently creates the second checkout instead of refusing or
detaching the primary deliberately.

What closing it takes: decide the intended behaviour for an unheld primary on the selected branch
(refuse naming the checkout, or detach it explicitly as part of the cut), then replace the
`--ignore-other-worktrees` fallback with that decision.
