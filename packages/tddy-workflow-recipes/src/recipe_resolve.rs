//! Single source of truth: CLI recipe name → [`WorkflowRecipe`] + [`SessionArtifactManifest`].
//!
//! Used by `tddy-coder` (recipe only) and `tddy-service` daemon (pair). Keep allowed names and error
//! text in one place when adding recipes.

use std::sync::Arc;

use tddy_git_exec_contract::GitProgram;
use tddy_session_worktree_api::api::session_worktrees::SessionWorktreeSetup;
use tddy_workflow_engine_api::api::WorkflowRecipe;

use crate::{
    approval_policy, BugfixRecipe, FreePromptingRecipe, GrillMeRecipe, MergePrRecipe, ReviewRecipe,
    TddRecipe, TddSmallRecipe,
};
use tddy_workflow_recipes_api::api::artifact_manifest::SessionArtifactManifest;
use tddy_workflow_recipes_api::api::artifact_manifest::SessionArtifactManifests;
use tddy_workflow_recipes_api::api::recipe_resolver::WorkflowRecipes;

/// Resolved workflow recipe plus its session-artifact manifest (same concrete type implements both).
pub type WorkflowRecipeAndManifest = (Arc<dyn WorkflowRecipe>, Arc<dyn SessionArtifactManifest>);

/// Error message for an unknown recipe name (CLI, YAML, daemon).
pub fn unknown_workflow_recipe_error(name: &str) -> String {
    let expected = approval_policy::supported_workflow_recipe_cli_names()
        .iter()
        .map(|n| format!("\"{}\"", n))
        .collect::<Vec<_>>()
        .join(", ");
    log::debug!(
        "unknown_workflow_recipe_error: name={:?} expected_one_of=[{}]",
        name,
        expected
    );
    format!(
        r#"unknown workflow recipe {:?} (expected one of: {})"#,
        name, expected
    )
}

/// Same as [`workflow_recipe_and_manifest_from_cli_name`] but only the workflow trait object.
pub fn resolve_workflow_recipe_from_cli_name(
    git: &GitProgram,
    worktrees: Arc<dyn SessionWorktreeSetup>,
    name: &str,
    fs: Arc<dyn tddy_fs_contract::Fs>,
) -> Result<Arc<dyn WorkflowRecipe>, String> {
    workflow_recipe_and_manifest_from_cli_name(git, worktrees, name, fs).map(|(r, _)| r)
}

/// Map a recipe name from `--recipe`, YAML, or `StartSession.recipe` to the active recipe **and**
/// its [`SessionArtifactManifest`] (same concrete type implements both traits).
pub fn workflow_recipe_and_manifest_from_cli_name(
    git: &GitProgram,
    worktrees: Arc<dyn SessionWorktreeSetup>,
    name: &str,
    fs: Arc<dyn tddy_fs_contract::Fs>,
) -> Result<WorkflowRecipeAndManifest, String> {
    let n = name.trim();
    log::debug!(
        "workflow_recipe_and_manifest_from_cli_name: input={:?}",
        name
    );
    match n {
        "" | "tdd" => {
            log::info!("workflow recipe resolved: tdd (TddRecipe)");
            let r: Arc<TddRecipe> = Arc::new(TddRecipe::new(worktrees, fs));
            Ok((
                r.clone() as Arc<dyn WorkflowRecipe>,
                r as Arc<dyn SessionArtifactManifest>,
            ))
        }
        "bugfix" => {
            log::info!("workflow recipe resolved: bugfix (BugfixRecipe)");
            let r: Arc<BugfixRecipe> = Arc::new(BugfixRecipe::new(worktrees, fs));
            Ok((
                r.clone() as Arc<dyn WorkflowRecipe>,
                r as Arc<dyn SessionArtifactManifest>,
            ))
        }
        "free-prompting" => {
            log::info!("workflow recipe resolved: free-prompting (FreePromptingRecipe)");
            let r: Arc<FreePromptingRecipe> = Arc::new(FreePromptingRecipe);
            Ok((
                r.clone() as Arc<dyn WorkflowRecipe>,
                r as Arc<dyn SessionArtifactManifest>,
            ))
        }
        "grill-me" => {
            log::info!("workflow recipe resolved: grill-me (GrillMeRecipe)");
            let r: Arc<GrillMeRecipe> = Arc::new(GrillMeRecipe::new(fs));
            Ok((
                r.clone() as Arc<dyn WorkflowRecipe>,
                r as Arc<dyn SessionArtifactManifest>,
            ))
        }
        "tdd-small" => {
            log::info!("workflow recipe resolved: tdd-small (TddSmallRecipe)");
            let r: Arc<TddSmallRecipe> = Arc::new(TddSmallRecipe::new(worktrees, fs));
            Ok((
                r.clone() as Arc<dyn WorkflowRecipe>,
                r as Arc<dyn SessionArtifactManifest>,
            ))
        }
        "review" => {
            log::info!("workflow recipe resolved: review (ReviewRecipe)");
            let r: Arc<ReviewRecipe> = Arc::new(ReviewRecipe::new(git.clone()));
            Ok((
                r.clone() as Arc<dyn WorkflowRecipe>,
                r as Arc<dyn SessionArtifactManifest>,
            ))
        }
        "merge-pr" => {
            log::info!("workflow recipe resolved: merge-pr (MergePrRecipe)");
            let r: Arc<MergePrRecipe> =
                Arc::new(MergePrRecipe::new(git.clone(), worktrees, fs));
            Ok((
                r.clone() as Arc<dyn WorkflowRecipe>,
                r as Arc<dyn SessionArtifactManifest>,
            ))
        }
        other => Err(unknown_workflow_recipe_error(other)),
    }
}

/// Builds the worktree setup a recipe's hooks run, from the git, plumbing and filesystem a caller
/// of the ports brings.
pub type WorktreeSetupFactory = fn(
    GitProgram,
    Arc<dyn tddy_git_api::api::GitPlumbing>,
    Arc<dyn tddy_fs_contract::Fs>,
) -> Arc<dyn SessionWorktreeSetup>;

/// The [`SessionArtifactManifests`] and [`WorkflowRecipes`] ports over the recipes of this crate.
pub struct RecipeManifests {
    /// How the recipes set up a session's worktree, chosen by the wiring.
    pub worktrees: WorktreeSetupFactory,
}

impl WorkflowRecipes for RecipeManifests {
    fn recipe_of(
        &self,
        git: &GitProgram,
        plumbing: Arc<dyn tddy_git_api::api::GitPlumbing>,
        recipe_name: &str,
        fs: Arc<dyn tddy_fs_contract::Fs>,
    ) -> Result<Arc<dyn WorkflowRecipe>, String> {
        let worktrees = (self.worktrees)(git.clone(), plumbing, Arc::clone(&fs));
        resolve_workflow_recipe_from_cli_name(git, worktrees, recipe_name, fs)
    }
}

impl SessionArtifactManifests for RecipeManifests {
    fn manifest_of(
        &self,
        git: &GitProgram,
        plumbing: Arc<dyn tddy_git_api::api::GitPlumbing>,
        recipe_name: &str,
        fs: Arc<dyn tddy_fs_contract::Fs>,
    ) -> Result<Arc<dyn SessionArtifactManifest>, String> {
        let worktrees = (self.worktrees)(git.clone(), plumbing, Arc::clone(&fs));
        workflow_recipe_and_manifest_from_cli_name(git, worktrees, recipe_name, fs)
            .map(|(_, manifest)| manifest)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::unused_worktree_setup;

    const THE_PORTS: RecipeManifests = RecipeManifests {
        worktrees: |_, _, _| unused_worktree_setup(),
    };

    #[test]
    fn resolved_recipes_are_distinct_by_name() {
        // When
        let (bugfix, _) = workflow_recipe_and_manifest_from_cli_name(
            &tddy_workspace_bins::git_stub::git_program(),
            unused_worktree_setup(),
            "bugfix",
            tddy_fs_testing::disk_fs(),
        )
        .expect("resolve bugfix");
        let (tdd, _) = workflow_recipe_and_manifest_from_cli_name(
            &tddy_workspace_bins::git_stub::git_program(),
            unused_worktree_setup(),
            "tdd",
            tddy_fs_testing::disk_fs(),
        )
        .expect("resolve tdd");

        // Then
        assert_ne!(bugfix.name(), tdd.name());
    }

    #[test]
    fn resolver_matches_free_function_for_tdd() {
        // When
        let a = resolve_workflow_recipe_from_cli_name(
            &tddy_workspace_bins::git_stub::git_program(),
            unused_worktree_setup(),
            "tdd",
            tddy_fs_testing::disk_fs(),
        )
        .expect("tdd");
        let b = workflow_recipe_and_manifest_from_cli_name(
            &tddy_workspace_bins::git_stub::git_program(),
            unused_worktree_setup(),
            "tdd",
            tddy_fs_testing::disk_fs(),
        )
        .expect("pair")
        .0;

        // Then
        assert_eq!(a.name(), b.name());
        let ga = a.start_goal();
        let gb = b.start_goal();
        assert_eq!(ga.as_str(), gb.as_str());
    }

    #[test]
    fn manifest_matches_recipe_for_tdd() {
        // When
        let (recipe, manifest) = workflow_recipe_and_manifest_from_cli_name(
            &tddy_workspace_bins::git_stub::git_program(),
            unused_worktree_setup(),
            "tdd",
            tddy_fs_testing::disk_fs(),
        )
        .expect("tdd");

        // Then
        assert_eq!(recipe.name(), "tdd");
        assert!(!manifest.known_artifacts().is_empty());
    }

    #[test]
    fn resolver_resolves_free_prompting() {
        // When
        let (r, _) = workflow_recipe_and_manifest_from_cli_name(
            &tddy_workspace_bins::git_stub::git_program(),
            unused_worktree_setup(),
            "free-prompting",
            tddy_fs_testing::disk_fs(),
        )
        .expect("resolve");

        // Then
        assert_eq!(r.name(), "free-prompting");
        assert_eq!(r.start_goal().as_str(), "prompting");
    }

    #[test]
    fn every_supported_recipe_name_resolves_to_a_manifest() {
        for name in tddy_agent_skills_start_slash::SHIPPED_WORKFLOW_RECIPE_CLI_NAMES {
            // When
            let manifest = THE_PORTS.manifest_of(
                &tddy_workspace_bins::git_stub::git_program(),
                tddy_git_testing::no_git_plumbing(),
                name,
                tddy_fs_testing::disk_fs(),
            );

            // Then
            assert!(manifest.is_ok(), "{name} must resolve");
        }
    }

    #[test]
    fn every_supported_recipe_name_resolves_through_the_port_to_a_recipe_of_that_name() {
        for name in tddy_agent_skills_start_slash::SHIPPED_WORKFLOW_RECIPE_CLI_NAMES {
            // When
            let recipe = THE_PORTS
                .recipe_of(
                    &tddy_workspace_bins::git_stub::git_program(),
                    tddy_git_testing::no_git_plumbing(),
                    name,
                    tddy_fs_testing::disk_fs(),
                )
                .unwrap_or_else(|refusal| panic!("{name} must resolve: {refusal}"));

            // Then
            assert_eq!(recipe.name(), *name);
        }
    }

    #[test]
    fn the_removed_stack_recipe_and_its_aliases_are_refused_naming_it() {
        for name in ["pr-stack", "plan-pr-stack", "orchestrate-pr-stack"] {
            // When
            let refusal = THE_PORTS
                .recipe_of(
                    &tddy_workspace_bins::git_stub::git_program(),
                    tddy_git_testing::no_git_plumbing(),
                    name,
                    tddy_fs_testing::disk_fs(),
                )
                .map(|_| ())
                .expect_err("a removed recipe does not resolve");

            // Then
            assert!(
                refusal.contains(name),
                "the refusal names {name:?}: {refusal}"
            );
        }
    }

    #[test]
    fn resolver_resolves_grill_me() {
        // When
        let (r, _) = workflow_recipe_and_manifest_from_cli_name(
            &tddy_workspace_bins::git_stub::git_program(),
            unused_worktree_setup(),
            "grill-me",
            tddy_fs_testing::disk_fs(),
        )
        .expect("resolve");

        // Then
        assert_eq!(r.name(), "grill-me");
        assert_eq!(r.start_goal().as_str(), "grill");
    }
}
