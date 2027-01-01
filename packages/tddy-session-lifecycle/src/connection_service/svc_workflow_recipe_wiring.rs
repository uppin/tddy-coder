//! The session host's source of workflow recipes.

use std::sync::Arc;

use super::DaemonSessionHost;

impl DaemonSessionHost {
    /// Install what finds the workflow recipe a managed session is driven by (builder). Without it
    /// a start or resume that names a recipe fails with `FAILED_PRECONDITION`.
    #[must_use]
    pub fn with_workflow_recipes(
        mut self,
        recipes: Arc<dyn tddy_workflow_recipes_api::api::recipe_resolver::WorkflowRecipes>,
    ) -> Self {
        self.debug_assert_rpc_families_not_installed("with_workflow_recipes");
        self.ports.workflow_recipes = Some(recipes);
        self
    }
}
