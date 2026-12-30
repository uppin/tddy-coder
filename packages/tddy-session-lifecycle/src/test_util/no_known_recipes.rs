//! A recipe-manifest source for the suites that list sessions through a host.

use std::sync::Arc;

use tddy_workflow_recipes_api::api::artifact_manifest::{
    SessionArtifactManifest, SessionArtifactManifests,
};

/// A manifest source that knows no recipe, so a session listing carries attachments alone. The
/// suites that list through a host pin no context document — the real manifests are
/// `tddy-workflow-recipes`' — but a listing on a host with no source at all fails.
pub struct NoKnownRecipes;

impl SessionArtifactManifests for NoKnownRecipes {
    fn manifest_of(
        &self,
        _git: &tddy_git_exec_contract::GitProgram,
        _plumbing: Arc<dyn tddy_git_api::api::GitPlumbing>,
        recipe_name: &str,
        _fs: Arc<dyn tddy_fs_contract::Fs>,
    ) -> Result<Arc<dyn SessionArtifactManifest>, String> {
        Err(format!("unknown workflow recipe {recipe_name:?}"))
    }
}
