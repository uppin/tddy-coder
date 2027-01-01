//! The `before_*` phase functions of the full TDD workflow: each one prepares the context and
//! prompt for one goal before its agent runs. `impl RunnerHooks` in the parent `hooks.rs` is their
//! only caller.

use std::error::Error;
use std::path::{Path, PathBuf};

use crate::context_header::prepend_context_header;
use crate::goal_model::resolve_model;
use tddy_changeset_api::api::store::read_changeset_on;
use tddy_changeset_format::changeset::model::update_state;
use tddy_graph::context::Context;
use tddy_workflow::ids::WorkflowState;
use tddy_workflow_engine_api::api::WorkflowRecipe;

use crate::tdd::{
    acceptance_tests, demo, evaluate, hooks_common, interview, red, refactor, update_docs,
    validate_subagents,
};
use tddy_workflow_recipes_api::api::artifact_manifest::SessionArtifactManifest;

pub(crate) fn before_interview(
    fs: &dyn tddy_fs_contract::Fs,
    context: &Context,
) -> Result<(), Box<dyn Error + Send + Sync>> {
    log::debug!(
        target: "tddy_workflow_recipes::tdd::hooks",
        "before_interview: preparing prompts and session_dir"
    );
    let session_dir: PathBuf = context
        .get_sync("session_dir")
        .or_else(|| context.get_sync("output_dir"))
        .ok_or("interview requires session_dir or output_dir")?;
    context.set_sync("session_dir", session_dir.clone());

    let feature_input: String = context.get_sync("feature_input").unwrap_or_default();
    if let Some(answers) = context.get_sync::<String>("answers") {
        if !answers.trim().is_empty() {
            context.set_sync(
                "prompt",
                interview::build_followup_prompt(&feature_input, &answers),
            );
            context.remove_sync("answers");
        } else {
            context.set_sync(
                "prompt",
                interview::build_interview_user_prompt(&feature_input),
            );
        }
    } else {
        context.set_sync(
            "prompt",
            interview::build_interview_user_prompt(&feature_input),
        );
    }
    context.set_sync("system_prompt", interview::system_prompt());
    if context
        .get_sync::<String>("session_id")
        .map(|s| s.trim().is_empty())
        .unwrap_or(true)
    {
        let session_id = uuid::Uuid::now_v7().to_string();
        log::debug!(
            target: "tddy_workflow_recipes::tdd::hooks",
            "before_interview: allocating new session_id (none in context)"
        );
        context.set_sync("session_id", session_id);
    } else {
        log::debug!(
            target: "tddy_workflow_recipes::tdd::hooks",
            "before_interview: keeping existing session_id (workflow session)"
        );
    }
    context.set_sync("is_resume", false);
    let model = context
        .get_sync::<String>("model")
        .unwrap_or_else(|| "sonnet".to_string());
    context.set_sync("model", model);
    if let Ok(mut cs) = read_changeset_on(fs, &session_dir) {
        update_state(&mut cs, WorkflowState::new("Interviewing"));
        hooks_common::write_changeset_logged(
            fs,
            &session_dir,
            &cs,
            "before_interview Interviewing",
        );
    }
    Ok(())
}

pub(crate) fn before_plan_with_interview(
    fs: &dyn tddy_fs_contract::Fs,
    context: &Context,
) -> Result<(), Box<dyn Error + Send + Sync>> {
    hooks_common::before_plan(fs, context)?;
    let session_dir: PathBuf = context
        .get_sync("session_dir")
        .ok_or("before_plan_with_interview requires session_dir")?;
    interview::apply_staged_interview_handoff_to_plan_context_on(fs, &session_dir, context)?;
    Ok(())
}

pub(crate) fn before_acceptance_tests(
    fs: &dyn tddy_fs_contract::Fs,
    session_dir: &Path,
    context: &Context,
    recipe: &dyn WorkflowRecipe,
    manifest: &dyn SessionArtifactManifest,
) -> Result<(), Box<dyn Error + Send + Sync>> {
    let prd = hooks_common::read_primary_session_document(fs, session_dir, manifest)?;
    let changeset = read_changeset_on(fs, session_dir).map_err(|e| e.to_string())?;
    let defaults = hooks_common::recipe_default_models_str(recipe);
    let model = resolve_model(
        Some(&changeset),
        "acceptance-tests",
        context.get_sync::<String>("model").as_deref(),
        Some(&defaults),
    );
    let answers: Option<String> = context.get_sync("answers");
    let prompt = match &answers {
        Some(a) => acceptance_tests::build_followup_prompt(&prd, a),
        None => acceptance_tests::build_prompt(&prd),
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
    context.set_sync("system_prompt", acceptance_tests::system_prompt());
    if context
        .get_sync::<String>("session_id")
        .map(|s| s.trim().is_empty())
        .unwrap_or(true)
    {
        let session_id = uuid::Uuid::now_v7().to_string();
        log::debug!(
            target: "tddy_workflow_recipes::tdd::hooks",
            "before_acceptance_tests: allocating new session_id (none in context)"
        );
        context.set_sync("session_id", session_id);
    }
    context.set_sync("is_resume", false);
    context.set_sync("session_dir", session_dir.to_path_buf());
    context.set_sync("model", model);
    if let Ok(mut cs) = read_changeset_on(fs, session_dir) {
        update_state(&mut cs, WorkflowState::new("AcceptanceTesting"));
        hooks_common::write_changeset_logged(
            fs,
            session_dir,
            &cs,
            "before_acceptance_tests AcceptanceTesting",
        );
    }
    Ok(())
}

pub(crate) fn before_red(
    fs: &dyn tddy_fs_contract::Fs,
    session_dir: &Path,
    context: &Context,
    recipe: &dyn WorkflowRecipe,
    manifest: &dyn SessionArtifactManifest,
) -> Result<(), Box<dyn Error + Send + Sync>> {
    let prd = hooks_common::read_primary_session_document(fs, session_dir, manifest)?;
    let at = fs
        .read_to_string(&(session_dir.join("acceptance-tests.md")))
        .map_err(|e| format!("read acceptance-tests.md: {}", e))?;
    let changeset = read_changeset_on(fs, session_dir).ok();
    let defaults = hooks_common::recipe_default_models_str(recipe);
    let model = resolve_model(
        changeset.as_ref(),
        "red",
        context.get_sync::<String>("model").as_deref(),
        Some(&defaults),
    );
    let answers: Option<String> = context.get_sync("answers");
    let prompt = match &answers {
        Some(a) => red::build_followup_prompt(&prd, &at, a),
        None => red::build_prompt(&prd, &at),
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
    context.set_sync("system_prompt", red::system_prompt());
    context.set_sync("session_dir", session_dir.to_path_buf());
    context.set_sync("model", model);
    if context
        .get_sync::<String>("session_id")
        .map(|s| s.trim().is_empty())
        .unwrap_or(true)
    {
        let session_id = uuid::Uuid::now_v7().to_string();
        log::debug!(
            target: "tddy_workflow_recipes::tdd::hooks",
            "before_red: allocating new session_id (none in context)"
        );
        context.set_sync("session_id", session_id);
    }
    context.set_sync("is_resume", false);
    if let Ok(mut cs) = read_changeset_on(fs, session_dir) {
        update_state(&mut cs, WorkflowState::new("RedTesting"));
        hooks_common::write_changeset_logged(fs, session_dir, &cs, "before_red RedTesting");
    }
    Ok(())
}

pub(crate) fn before_demo(
    fs: &dyn tddy_fs_contract::Fs,
    session_dir: &Path,
    context: &Context,
    manifest: &dyn SessionArtifactManifest,
) -> Result<(), Box<dyn Error + Send + Sync>> {
    let demo_plan = fs
        .read_to_string(&(session_dir.join("demo-plan.md")))
        .map_err(|e| format!("read demo-plan.md: {}", e))?;
    let prompt = format!(
        "Execute the demo described in demo-plan.md:\n\n{}",
        demo_plan
    );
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
    context.set_sync("system_prompt", demo::system_prompt());
    context.set_sync("session_dir", session_dir.to_path_buf());
    context.set_sync("session_id", session_id);
    context.set_sync("is_resume", true);
    if let Ok(mut cs) = read_changeset_on(fs, session_dir) {
        update_state(&mut cs, WorkflowState::new("DemoRunning"));
        hooks_common::write_changeset_logged(fs, session_dir, &cs, "before_demo DemoRunning");
    }
    Ok(())
}

pub(crate) fn before_evaluate(
    fs: &dyn tddy_fs_contract::Fs,
    session_dir: &Path,
    context: &Context,
    _recipe: &dyn WorkflowRecipe,
    manifest: &dyn SessionArtifactManifest,
) -> Result<(), Box<dyn Error + Send + Sync>> {
    let prd = hooks_common::read_primary_session_document_optional(fs, session_dir, manifest);
    let changeset_raw = fs
        .read_to_string(&(session_dir.join("changeset.yaml")))
        .ok();
    let prompt = evaluate::build_prompt(prd.as_deref(), changeset_raw.as_deref());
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
    context.set_sync("system_prompt", evaluate::system_prompt());
    context.set_sync("session_dir", session_dir.to_path_buf());
    context.set_sync("session_id", session_id);
    context.set_sync("is_resume", true);
    if let Ok(mut cs) = read_changeset_on(fs, session_dir) {
        update_state(&mut cs, WorkflowState::new("Evaluating"));
        hooks_common::write_changeset_logged(fs, session_dir, &cs, "before_evaluate Evaluating");
    }
    Ok(())
}

pub(crate) fn before_validate(
    fs: &dyn tddy_fs_contract::Fs,
    session_dir: &Path,
    context: &Context,
    manifest: &dyn SessionArtifactManifest,
) -> Result<(), Box<dyn Error + Send + Sync>> {
    let eval_report = fs
        .read_to_string(&(session_dir.join("evaluation-report.md")))
        .map_err(|e| format!("read evaluation-report.md: {}", e))?;
    let prompt = validate_subagents::build_prompt(&eval_report);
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
    context.set_sync("system_prompt", validate_subagents::system_prompt());
    context.set_sync("session_dir", session_dir.to_path_buf());
    context.set_sync("session_id", session_id);
    context.set_sync("is_resume", true);
    if let Ok(mut cs) = read_changeset_on(fs, session_dir) {
        update_state(&mut cs, WorkflowState::new("Validating"));
        hooks_common::write_changeset_logged(fs, session_dir, &cs, "before_validate Validating");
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
