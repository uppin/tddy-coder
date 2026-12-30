//! The session host's source of workflow-recipe manifests.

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
}
