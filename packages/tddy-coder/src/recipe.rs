//! Workflow recipe resolution for CLI and config (`tdd` | `bugfix`).
//!
//! Asks the [`WorkflowRecipes`] port the binary hands in (single source of truth).

use std::sync::Arc;
use tddy_agent_skills_start_slash::DEFAULT_UNSPECIFIED_WORKFLOW_RECIPE_CLI_NAME;
use tddy_git_api::api::GitPlumbing;
use tddy_git_exec_contract::GitProgram;

use tddy_core::WorkflowRecipe;
use tddy_workflow_recipes_api::api::goal_reports::GoalReports;
use tddy_workflow_recipes_api::api::recipe_resolver::WorkflowRecipes;

#[cfg(test)]
pub(crate) mod one_goal_recipe;

/// What a run works with, all handed in by the binary: the resolved git program, the plumbing its
/// workflows drive that program through, its recipes and what reads their reports.
#[derive(Clone)]
pub struct RunGit {
    pub program: GitProgram,
    pub plumbing: Arc<dyn GitPlumbing>,
    /// The recipes its workflows are chosen from.
    pub recipes: Arc<dyn WorkflowRecipes>,
    /// What reads the goal reports the plain CLI prints.
    pub reports: Arc<dyn GoalReports>,
}

/// When `--recipe` is omitted and there is no persisted non-empty `recipe` in `changeset.yaml`,
/// this CLI name is used (PRD: default is `free-prompting`, not `tdd`).
pub fn default_unspecified_workflow_recipe_cli_name() -> &'static str {
    log::debug!(
        "default_unspecified_workflow_recipe_cli_name -> {:?}",
        DEFAULT_UNSPECIFIED_WORKFLOW_RECIPE_CLI_NAME
    );
    log::info!(
        "default unspecified workflow recipe CLI name is {}",
        DEFAULT_UNSPECIFIED_WORKFLOW_RECIPE_CLI_NAME
    );
    DEFAULT_UNSPECIFIED_WORKFLOW_RECIPE_CLI_NAME
}

/// Central entry for constructing a [`WorkflowRecipe`] from CLI/config (PRD: recipe factory).
///
/// Asks the run's [`WorkflowRecipes`].
#[derive(Debug, Default, Clone, Copy)]
pub struct WorkflowRecipeResolver;

impl WorkflowRecipeResolver {
    pub fn from_cli_name(
        git: &RunGit,
        fs: &std::sync::Arc<dyn tddy_fs_contract::Fs>,
        name: &str,
    ) -> Result<Arc<dyn WorkflowRecipe>, String> {
        log::debug!("WorkflowRecipeResolver::from_cli_name(name={:?})", name);
        disk_recipe(git, fs, name)
    }
}

/// The recipe `name` (trimmed) names, running `git` over `fs`.
pub(crate) fn disk_recipe(
    git: &RunGit,
    fs: &std::sync::Arc<dyn tddy_fs_contract::Fs>,
    name: &str,
) -> Result<Arc<dyn WorkflowRecipe>, String> {
    git.recipes
        .recipe_of(&git.program, git.plumbing.clone(), name.trim(), fs.clone())
}

/// Granular tests for default unspecified recipe resolution.
#[cfg(test)]
mod default_recipe_tests {
    use super::default_unspecified_workflow_recipe_cli_name;

    #[test]
    fn default_unspecified_cli_name_is_free_prompting() {
        assert_eq!(
            default_unspecified_workflow_recipe_cli_name(),
            "free-prompting"
        );
    }
}
