//! Workflow recipe resolution for CLI and config (`tdd` | `bugfix`).
//!
//! Delegates to [`tddy_workflow_recipes::resolve_workflow_recipe_from_cli_name`] (single source of truth).

use std::sync::Arc;
use tddy_agent_skills_start_slash::DEFAULT_UNSPECIFIED_WORKFLOW_RECIPE_CLI_NAME;
use tddy_git_api::api::GitPlumbing;
use tddy_git_exec_contract::GitProgram;

use tddy_core::WorkflowRecipe;
use tddy_workflow_recipes::recipe_resolve::WorktreeSetupFactory;
pub use tddy_workflow_recipes::resolve_workflow_recipe_from_cli_name;

/// The git a run works with, both handed in by the binary: the resolved program, and the
/// plumbing its workflows drive that program through.
#[derive(Clone)]
pub struct RunGit {
    pub program: GitProgram,
    pub plumbing: Arc<dyn GitPlumbing>,
    /// How its recipes set up a session's worktree.
    pub worktrees: WorktreeSetupFactory,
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
/// Delegates to [`resolve_workflow_recipe_from_cli_name`].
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
    let worktrees = (git.worktrees)(git.program.clone(), git.plumbing.clone(), fs.clone());
    resolve_workflow_recipe_from_cli_name(&git.program, worktrees, name.trim(), fs.clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolver_matches_exported_function() {
        let a = resolve_workflow_recipe_from_cli_name(
            &tddy_workspace_bins::git_stub::git_program(),
            tddy_core::git_session_worktree_setup(
                tddy_workspace_bins::git_stub::git_program(),
                tddy_git_testing::no_git_plumbing(),
                tddy_fs_testing::disk_fs(),
            ),
            "tdd",
            std::sync::Arc::new(tddy_fs_testing::DiskFs),
        )
        .expect("tdd");
        let b = WorkflowRecipeResolver::from_cli_name(
            &RunGit {
                program: tddy_workspace_bins::git_stub::git_program(),
                plumbing: tddy_git_testing::no_git_plumbing(),
                worktrees: tddy_core::git_session_worktree_setup,
            },
            &tddy_fs_testing::disk_fs(),
            "tdd",
        )
        .expect("tdd via resolver");
        assert_eq!(a.name(), b.name());
    }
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
