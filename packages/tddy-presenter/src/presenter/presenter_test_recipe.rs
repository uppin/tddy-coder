//! Minimal [`WorkflowRecipe`] for presenter unit tests only.
//! `tddy-core` must not dev-depend on `tddy-workflow-recipes` (avoids two copies of this crate
//! and broken `dyn WorkflowRecipe` casts).

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

use crate::backend::CodingBackend;
use tddy_graph::graph::GraphBuilder;
use tddy_graph::hooks::RunnerHooks;
use tddy_workflow::hints::{GoalHints, PermissionHint};
use tddy_workflow::ids::{GoalId, WorkflowState};
use tddy_workflow_engine_api::api::{WorkflowEventSender, WorkflowRecipe};

/// Mirrors `tddy_workflow_recipes::permissions::plan_allowlist` for this test-only recipe.
/// `tddy-core` does not depend on recipes; keep entries aligned when plan tools change.
fn presenter_test_plan_allowed_tools() -> Vec<String> {
    vec![
        "Read".to_string(),
        "Glob".to_string(),
        "Grep".to_string(),
        "SemanticSearch".to_string(),
        "AskUserQuestion".to_string(),
        "ExitPlanMode".to_string(),
        "Bash(tddy-tools *)".to_string(),
    ]
}

/// No-op hooks used when presenter tests never start a real workflow.
struct NoopHooks;

impl RunnerHooks for NoopHooks {
    fn before_task(
        &self,
        _task_id: &str,
        _context: &tddy_graph::context::Context,
    ) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        Ok(())
    }

    fn after_task(
        &self,
        _task_id: &str,
        _context: &tddy_graph::context::Context,
        _result: &tddy_graph::task::TaskResult,
    ) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        Ok(())
    }

    fn on_error(
        &self,
        _task_id: &str,
        _context: &tddy_graph::context::Context,
        _error: &(dyn std::error::Error + Send + Sync),
    ) {
    }
}

/// Empty graph + noop hooks — sufficient for presenter tests that only inject events.
#[derive(Debug, Clone, Copy, Default)]
pub struct EmptyPresenterTestRecipe;

impl WorkflowRecipe for EmptyPresenterTestRecipe {
    fn name(&self) -> &str {
        "empty_presenter_test"
    }

    fn build_graph(
        &self,
        _backend: Arc<dyn CodingBackend>,
        _fs: Arc<dyn tddy_fs_contract::Fs>,
        _tasks: Arc<dyn tddy_workflow_engine_api::api::GoalTasks>,
    ) -> tddy_graph::graph::Graph {
        GraphBuilder::new("empty_presenter_test").build()
    }

    fn create_hooks(&self, _event_tx: Option<WorkflowEventSender>) -> Arc<dyn RunnerHooks> {
        Arc::new(NoopHooks)
    }

    fn goal_hints(&self, goal_id: &GoalId) -> Option<GoalHints> {
        if goal_id.as_str() == "plan" {
            Some(GoalHints {
                display_name: "plan".to_string(),
                permission: PermissionHint::ReadOnly,
                allowed_tools: presenter_test_plan_allowed_tools(),
                default_model: None,
                agent_output: false,
                agent_cli_plan_mode: true,
                claude_nonzero_exit_ok_if_structured_response: true,
            })
        } else {
            None
        }
    }

    fn goal_ids(&self) -> Vec<GoalId> {
        vec![GoalId::new("plan")]
    }

    fn submit_key(&self, goal_id: &GoalId) -> GoalId {
        goal_id.clone()
    }

    fn next_goal_for_state(&self, _state: &WorkflowState) -> Option<GoalId> {
        None
    }

    fn status_for_state(&self, _state: &WorkflowState) -> &'static str {
        "Active"
    }

    fn initial_state(&self) -> WorkflowState {
        WorkflowState::new("Init")
    }

    fn start_goal(&self) -> GoalId {
        GoalId::new("plan")
    }

    fn default_models(&self) -> BTreeMap<GoalId, String> {
        BTreeMap::new()
    }

    fn uses_primary_session_document(&self) -> bool {
        true
    }

    fn read_primary_session_document_utf8(&self, session_dir: &Path) -> Option<String> {
        let candidates = tddy_workflow::session_artifact_candidates(session_dir, "SessionDoc.md");
        tddy_fs_contract::first_existing_file(&tddy_fs_testing::DiskFs, candidates)
            .and_then(|p| tddy_fs_contract::Fs::read_to_string(&tddy_fs_testing::DiskFs, &p).ok())
    }

    fn goal_requires_session_dir(&self, _goal_id: &GoalId) -> bool {
        false
    }

    fn plain_goal_cli_output(
        &self,
        _goal_id: &GoalId,
        _output: Option<&str>,
        _session_dir: &Path,
    ) -> Result<(), String> {
        Ok(())
    }
}

/// The test's [`HeadReader`]: asks git itself. The filesystem resolver is tested where it lives, in
/// `tddy-session-worktree`.
pub(crate) struct GitRevParseHeadReader;

impl tddy_session_worktree_api::api::head::HeadReader for GitRevParseHeadReader {
    fn read_head_commit(&self, worktree_root: &Path) -> String {
        match tddy_workspace_bins::git_stub::command()
            .args(["rev-parse", "HEAD"])
            .current_dir(worktree_root)
            .output()
        {
            Ok(output) if output.status.success() => {
                String::from_utf8_lossy(&output.stdout).trim().to_string()
            }
            _ => String::new(),
        }
    }
}
