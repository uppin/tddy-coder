//! The `before_*` phase functions of the `tdd-small` workflow: each one prepares the context and
//! prompt for one goal, including the merged red phase. `impl RunnerHooks` in the parent `hooks.rs`
//! is their only caller.

use std::error::Error;
use std::path::{Path, PathBuf};

use crate::context_header::prepend_context_header;
use crate::goal_model::resolve_model;
use tddy_changeset_api::api::store::read_changeset_on;
use tddy_changeset_format::changeset::model::update_state;
use tddy_core::workflow::recipe::WorkflowRecipe;
use tddy_graph::context::Context;
use tddy_workflow::ids::WorkflowState;

use crate::github_pr_tools::github_pr_tools_available;
use crate::tdd::{hooks_common, refactor, update_docs};
use crate::tdd_small::{
    post_green_review,
    red::{build_merged_red_followup_prompt, build_merged_red_prompt, merged_red_system_prompt},
};
use tddy_workflow_recipes_api::api::artifact_manifest::SessionArtifactManifest;

pub(crate) fn before_merged_red(
    fs: &dyn tddy_fs_contract::Fs,
    session_dir: &Path,
    context: &Context,
    recipe: &dyn WorkflowRecipe,
    manifest: &dyn SessionArtifactManifest,
) -> Result<(), Box<dyn Error + Send + Sync>> {
    log::info!(
        "[tdd-small hooks] before_merged_red: session_dir={:?}",
        session_dir
    );
    let prd = hooks_common::read_primary_session_document(fs, session_dir, manifest)?;
    let at = fs
        .read_to_string(&(session_dir.join("acceptance-tests.md")))
        .unwrap_or_default();
    let changeset = read_changeset_on(fs, session_dir).map_err(|e| e.to_string())?;
    let defaults = hooks_common::recipe_default_models_str(recipe);
    let model = resolve_model(
        Some(&changeset),
        "red",
        context.get_sync::<String>("model").as_deref(),
        Some(&defaults),
    );
    let answers: Option<String> = context.get_sync("answers");
    let prompt = match &answers {
        Some(a) => build_merged_red_followup_prompt(&prd, &at, a),
        None => build_merged_red_prompt(&prd, &at),
    };
    let repo_dir: Option<PathBuf> = context
        .get_sync("worktree_dir")
        .or_else(|| context.get_sync("output_dir"));
    let ctx_artifacts = manifest.context_header_filenames();
    let prompt = prepend_context_header(
        fs,
        prompt,
        Some(session_dir),
        repo_dir.as_deref(),
        &ctx_artifacts,
    );
    context.set_sync("prompt", prompt);
    // The PR tools are advertised only when this session's host answers their token requests; the
    // driver of the workflow says so in the context.
    context.set_sync(
        "system_prompt",
        merged_red_system_prompt(github_pr_tools_available(context)),
    );
    let session_id = uuid::Uuid::now_v7().to_string();
    context.set_sync("session_id", session_id);
    context.set_sync("is_resume", false);
    context.set_sync("session_dir", session_dir.to_path_buf());
    context.set_sync("model", model);
    if let Ok(mut cs) = read_changeset_on(fs, session_dir) {
        update_state(&mut cs, WorkflowState::new("RedTesting"));
        hooks_common::write_changeset_logged(fs, session_dir, &cs, "before_merged_red RedTesting");
    }
    Ok(())
}

pub(crate) fn before_post_green_review(
    fs: &dyn tddy_fs_contract::Fs,
    session_dir: &Path,
    context: &Context,
    _recipe: &dyn WorkflowRecipe,
    manifest: &dyn SessionArtifactManifest,
) -> Result<(), Box<dyn Error + Send + Sync>> {
    log::info!("[tdd-small hooks] before_post_green_review");
    let prd = hooks_common::read_primary_session_document_optional(fs, session_dir, manifest);
    let changeset_raw = fs
        .read_to_string(&(session_dir.join("changeset.yaml")))
        .ok();
    let prompt = post_green_review::build_prompt(prd.as_deref(), changeset_raw.as_deref());
    let session_id = hooks_common::resolve_agent_session_id(fs, session_dir)?;
    context.set_sync("prompt", prompt);
    context.set_sync("system_prompt", post_green_review::system_prompt());
    context.set_sync("session_dir", session_dir.to_path_buf());
    context.set_sync("session_id", session_id);
    context.set_sync("is_resume", true);
    if let Ok(mut cs) = read_changeset_on(fs, session_dir) {
        update_state(&mut cs, WorkflowState::new("Evaluating"));
        hooks_common::write_changeset_logged(
            fs,
            session_dir,
            &cs,
            "before_post_green_review Evaluating",
        );
    }
    Ok(())
}

pub(crate) fn before_refactor(
    fs: &dyn tddy_fs_contract::Fs,
    session_dir: &Path,
    context: &Context,
    manifest: &dyn SessionArtifactManifest,
) -> Result<(), Box<dyn Error + Send + Sync>> {
    let refactor_plan = fs
        .read_to_string(&(session_dir.join("refactoring-plan.md")))
        .map_err(|e| format!("read refactoring-plan.md: {}", e))?;
    let prompt = refactor::build_prompt(&refactor_plan);
    let repo_dir: Option<PathBuf> = context
        .get_sync("worktree_dir")
        .or_else(|| context.get_sync("output_dir"));
    let ctx_artifacts = manifest.context_header_filenames();
    let prompt = prepend_context_header(
        fs,
        prompt,
        Some(session_dir),
        repo_dir.as_deref(),
        &ctx_artifacts,
    );
    let session_id = hooks_common::resolve_agent_session_id(fs, session_dir)?;
    context.set_sync("prompt", prompt);
    context.set_sync("system_prompt", refactor::system_prompt());
    context.set_sync("session_dir", session_dir.to_path_buf());
    context.set_sync("session_id", session_id);
    context.set_sync("is_resume", true);
    if let Ok(mut cs) = read_changeset_on(fs, session_dir) {
        update_state(&mut cs, WorkflowState::new("Refactoring"));
        hooks_common::write_changeset_logged(fs, session_dir, &cs, "before_refactor Refactoring");
    }
    Ok(())
}

pub(crate) fn before_update_docs(
    fs: &dyn tddy_fs_contract::Fs,
    manifest: &dyn SessionArtifactManifest,
    session_dir: &Path,
    context: &Context,
) -> Result<(), Box<dyn Error + Send + Sync>> {
    let mut artifacts = Vec::new();
    for (key, filename) in manifest.known_artifacts() {
        let available = if *key == "prd" {
            manifest
                .primary_document_basename()
                .map(|bn| crate::resolve_session_artifact_on(fs, session_dir, &bn).is_some())
                .unwrap_or(false)
        } else {
            session_dir.join(filename).exists()
                || session_dir.join("artifacts").join(filename).exists()
        };
        if available {
            artifacts.push(format!("- {}: available", filename));
        }
    }
    if session_dir.join("changeset.yaml").exists() {
        artifacts.push("- changeset.yaml: available".to_string());
    }
    let artifacts_summary = if artifacts.is_empty() {
        "No artifacts found.".to_string()
    } else {
        artifacts.join("\n")
    };
    let prompt = update_docs::build_prompt(&artifacts_summary);
    context.set_sync("prompt", prompt);

    let mut system_prompt = update_docs::system_prompt();
    if let Ok(cs) = read_changeset_on(fs, session_dir) {
        if let Some(ref branch) = cs.branch {
            system_prompt.push_str("\n\n**FINAL STEP**: After completing all documentation updates, commit all modifications with a descriptive message and push to the remote branch: ");
            system_prompt.push_str(branch);
            system_prompt.push('.');
        }
    }
    context.set_sync("system_prompt", system_prompt);
    context.set_sync("session_dir", session_dir.to_path_buf());
    let session_id = hooks_common::resolve_agent_session_id(fs, session_dir)?;
    context.set_sync("session_id", session_id);
    context.set_sync("is_resume", true);
    if let Ok(mut cs) = read_changeset_on(fs, session_dir) {
        update_state(&mut cs, WorkflowState::new("UpdatingDocs"));
        hooks_common::write_changeset_logged(
            fs,
            session_dir,
            &cs,
            "before_update_docs UpdatingDocs",
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tdd_small::red::TDD_SMALL_GITHUB_PR_TOOLS_AWARENESS;
    use crate::TddSmallRecipe;
    use tddy_changeset_format::changeset::model::Changeset;
    use tddy_workflow::context_keys::GITHUB_PR_TOOLS_AVAILABLE_KEY;

    /// A session directory holding the planning document merged red reads.
    fn a_session_with_a_prd() -> tempfile::TempDir {
        let dir = tempfile::tempdir().expect("a temporary directory");
        std::fs::write(dir.path().join("PRD.md"), "# PRD\n\nDo the thing.\n").expect("a PRD");
        tddy_changeset_api::api::store::write_changeset_on(
            &tddy_fs_testing::DiskFs,
            dir.path(),
            &Changeset::default(),
        )
        .expect("a changeset");
        dir
    }

    fn the_merged_red_system_prompt(session_dir: &Path, context: &Context) -> String {
        before_merged_red(
            &tddy_fs_testing::DiskFs,
            session_dir,
            context,
            &TddSmallRecipe::new(
                tddy_workspace_bins::git_stub::git_program(),
                tddy_git_testing::no_git_plumbing(),
                tddy_fs_testing::disk_fs(),
            ),
            &TddSmallRecipe::new(
                tddy_workspace_bins::git_stub::git_program(),
                tddy_git_testing::no_git_plumbing(),
                tddy_fs_testing::disk_fs(),
            ),
        )
        .expect("merged red is prepared");
        context
            .get_sync::<String>("system_prompt")
            .expect("a system prompt")
    }

    #[test]
    fn merged_red_does_not_advertise_the_pr_tools_when_the_session_cannot_authenticate_them() {
        // Given a session whose context says nothing about a credential
        let dir = a_session_with_a_prd();
        let context = Context::new();

        // When merged red is prepared
        let prompt = the_merged_red_system_prompt(dir.path(), &context);

        // Then the prompt does not promise tools a refusal would withhold
        assert!(!prompt.contains(TDD_SMALL_GITHUB_PR_TOOLS_AWARENESS));
    }

    #[test]
    fn merged_red_advertises_the_pr_tools_when_the_session_can_authenticate_them() {
        // Given a session whose host answers the tools' token requests
        let dir = a_session_with_a_prd();
        let context = Context::new();
        context.set_sync(GITHUB_PR_TOOLS_AVAILABLE_KEY, true);

        // When merged red is prepared
        let prompt = the_merged_red_system_prompt(dir.path(), &context);

        // Then the prompt names them
        assert!(prompt.contains(TDD_SMALL_GITHUB_PR_TOOLS_AWARENESS));
    }
}
