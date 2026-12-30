//! The changeset a starting session's worktree setup reads.

use super::*;

/// What a starting session's changeset is written from: the branch it asked for, the rules that
/// resolve it, and what started or manages the session.
pub struct InitialChangeset<'a> {
    pub session_id: &'a str,
    pub branch: &'a tddy_worktree_service_api::api::branch_intent::BranchIntentRequest<'a>,
    pub policy: tddy_worktree_service_api::api::branch_intent::BranchIntentPolicy,
    pub project_main_branch_ref: Option<&'a str>,
    pub orchestrator: Option<&'a OrchestratorLink>,
    pub managed_recipe: Option<&'a dyn tddy_core::workflow::recipe::WorkflowRecipe>,
}

/// Resolve a starting session's branch intent and write the changeset its worktree setup reads.
///
/// The changeset names the orchestrator a session was started by or a stack child was spawned by, and a managed session's
/// recipe. A managed session also seeds the recipe's start goal, so `changeset.yaml` reflects the
/// workflow position immediately; the per-session controller advances it from there on
/// `transition`. Returns the intent, which decides whether the new branch is pushed.
pub fn write_initial_changeset(
    fs: &dyn tddy_fs_contract::Fs,
    session_dir: &Path,
    initial: InitialChangeset<'_>,
) -> Result<BranchWorktreeIntent, Status> {
    let InitialChangeset {
        session_id,
        branch,
        policy,
        project_main_branch_ref,
        orchestrator,
        managed_recipe,
    } = initial;
    let tddy_worktree_service_api::api::branch_intent::ResolvedBranchWorkflow { intent, workflow } =
        tddy_worktree_service_api::api::branch_intent::resolve_branch_workflow(
            session_id,
            branch,
            policy,
            project_main_branch_ref,
        )?;
    let mut cs = tddy_core::Changeset {
        workflow: Some(workflow),
        orchestrator_session_id: orchestrator.map(|link| link.session_id.clone()),
        orchestrator_daemon_instance_id: orchestrator
            .and_then(|link| link.daemon_instance_id.clone()),
        recipe: managed_recipe.map(|r| r.name().to_string()),
        ..tddy_core::Changeset::default()
    };
    if let Some(recipe) = managed_recipe {
        tddy_core::changeset::update_state(
            &mut cs,
            tddy_core::workflow::ids::WorkflowState::new(recipe.start_goal().as_str()),
        );
    }
    tddy_core::write_changeset_on(fs, session_dir, &cs)
        .map_err(|e| Status::internal(format!("failed to write changeset: {}", e)))?;
    Ok(intent)
}
