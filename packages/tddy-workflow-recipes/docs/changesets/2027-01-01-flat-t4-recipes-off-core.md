# 2027-01-01 — The recipes take their tasks and worktree setup through interfaces

**Type:** Refactor

- The crate no longer depends on `tddy-core`.
- Recipes that create worktrees, and their hooks, are constructed with a `SessionWorktreeSetup`; `RecipeManifests`
  carries the factory that makes one.
- `build_graph` and the three public graph functions take `GoalTasks`.
- Hooks return their output sinks from `on_enter_task`.

Cross-package: [2027-01-01-flat-t4-recipes-off-core.md](../../../../docs/dev/changesets/2027-01-01-flat-t4-recipes-off-core.md).
