# 2026-12-31 — A port that finds a recipe by name

**Type:** Refactor

- The api has `recipe_resolver::WorkflowRecipes`, implemented by `RecipeManifests`.
- The api's `recipe_names` module is gone: the names are
  `tddy_agent_skills_start_slash::SHIPPED_WORKFLOW_RECIPE_CLI_NAMES`.

Cross-package: [2026-12-31-flat-t4-agent-launch-recipes.md](../../../../docs/dev/changesets/2026-12-31-flat-t4-agent-launch-recipes.md).
