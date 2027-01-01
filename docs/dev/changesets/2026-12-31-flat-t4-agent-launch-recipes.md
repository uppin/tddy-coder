# 2026-12-31 — Agent launch asks for a workflow recipe through a port

**Type:** Refactor

- `tddy-agent-launch` no longer depends on `tddy-workflow-recipes`: it names the `WorkflowRecipes`
  port of the recipes' api, which `tddy-daemon` installs with
  `DaemonSessionHost::with_workflow_recipes`. `RecipeManifests` implements it.
- A host without the port refuses a start or resume that names a recipe with `FAILED_PRECONDITION`.
  A session with no recipe never asks for it.
- The supported recipe names are written once, as
  `tddy_agent_skills_start_slash::SHIPPED_WORKFLOW_RECIPE_CLI_NAMES`; the recipes api no longer has
  a `recipe_names` module.
- `managed_codebase_workflow_acceptance` is in `tddy-session-lifecycle/whole/wiring-tests`.
- The recipes' api depends on the workflow engine's api (`WorkflowRecipe`).
- Allowlist row P36 is cut.

Node 37b of `#flat-t4` (#1655).
