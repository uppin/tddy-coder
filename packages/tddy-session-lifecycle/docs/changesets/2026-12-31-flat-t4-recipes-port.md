# 2026-12-31 — The session host is given the workflow recipes

**Type:** Refactor

- `DaemonSessionHost::with_workflow_recipes` installs the `WorkflowRecipes` port that managed starts
  and resumes use.
- The suites that reach it install the real recipes, a one-goal fixture
  (`tests/support/one_goal_recipe.rs`) or `NoKnownRecipes`.

Cross-package: [2026-12-31-flat-t4-agent-launch-recipes.md](../../../../docs/dev/changesets/2026-12-31-flat-t4-agent-launch-recipes.md).
