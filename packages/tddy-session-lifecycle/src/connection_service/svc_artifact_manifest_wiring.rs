//! The session host's sources of workflow recipes and of their manifests.

use std::sync::Arc;

use super::DaemonSessionHost;

impl DaemonSessionHost {
    /// Install what finds each session's recipe manifest (builder), for the context documents a
    /// session listing carries. Without it listing sessions fails with `FAILED_PRECONDITION`.
    #[must_use]
    pub fn with_artifact_manifests(
        mut self,
        manifests: Arc<
            dyn tddy_workflow_recipes_api::api::artifact_manifest::SessionArtifactManifests,
        >,
    ) -> Self {
        self.debug_assert_rpc_families_not_installed("with_artifact_manifests");
        self.ports.artifact_manifests = Some(manifests);
        self
    }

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
