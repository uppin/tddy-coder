//! The port that finds a workflow recipe by its name.

use std::sync::Arc;

use tddy_fs_contract::Fs;
use tddy_git_api::api::GitPlumbing;
use tddy_git_exec_contract::GitProgram;
use tddy_workflow_engine_api::api::recipe::WorkflowRecipe;

/// The workflow recipes, by name.
pub trait WorkflowRecipes: Send + Sync {
    /// The recipe `recipe_name` names. `Err` is the unknown-recipe message.
    fn recipe_of(
        &self,
        git: &GitProgram,
        plumbing: Arc<dyn GitPlumbing>,
        recipe_name: &str,
        fs: Arc<dyn Fs>,
    ) -> Result<Arc<dyn WorkflowRecipe>, String>;
}
