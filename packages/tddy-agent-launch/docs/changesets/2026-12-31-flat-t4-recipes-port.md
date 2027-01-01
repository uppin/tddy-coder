# 2026-12-31 — Workflow recipes are resolved through a port

**Type:** Refactor

- `LaunchSessions` holds `workflow_recipes`, the `WorkflowRecipes` port; `managed_recipe_for` is its
  method. The Bazel target names the recipes' api alone.
- Without the port a start or resume that names a recipe is refused: "this session host was given no
  workflow recipes".

Cross-package: [2026-12-31-flat-t4-agent-launch-recipes.md](../../../../docs/dev/changesets/2026-12-31-flat-t4-agent-launch-recipes.md).
