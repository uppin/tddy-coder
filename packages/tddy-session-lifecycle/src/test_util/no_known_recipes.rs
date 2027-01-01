//! A recipe source for the suites whose hosts need one that knows no recipe.

use std::sync::Arc;

use tddy_workflow_recipes_api::api::artifact_manifest::{
    SessionArtifactManifest, SessionArtifactManifests,
};
use tddy_workflow_recipes_api::api::recipe_resolver::WorkflowRecipes;

/// A source that knows no recipe, so a session listing carries attachments alone and a managed
/// start that names a recipe is refused as naming an unknown one. The suites that list through a
/// host pin no context document — the real recipes are `tddy-workflow-recipes`' — but a listing on
/// a host with no source at all fails.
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

impl WorkflowRecipes for NoKnownRecipes {
    fn recipe_of(
        &self,
        _git: &tddy_git_exec_contract::GitProgram,
        _plumbing: Arc<dyn tddy_git_api::api::GitPlumbing>,
        recipe_name: &str,
        _fs: Arc<dyn tddy_fs_contract::Fs>,
    ) -> Result<Arc<dyn tddy_core::workflow::recipe::WorkflowRecipe>, String> {
        Err(format!("unknown workflow recipe {recipe_name:?}"))
    }
}
