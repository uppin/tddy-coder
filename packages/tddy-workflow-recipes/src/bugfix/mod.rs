//! Bug-fix workflow: **interview** → **analyze** → **reproduce** with clarification (demo-ready recipe).

mod analyze;
mod hooks;
pub mod interview;

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;
use tddy_git_exec_contract::GitProgram;

pub use hooks::BugfixWorkflowHooks;

use tddy_core::backend::{ClarificationQuestion, CodingBackend};
use tddy_core::workflow::recipe::{WorkflowEventSender, WorkflowRecipe};
use tddy_core::workflow::task::BackendInvokeTask;
use tddy_graph::context::Context;
use tddy_graph::graph::{Graph, GraphBuilder};
use tddy_graph::hooks::RunnerHooks;
use tddy_graph::task::EndTask;
use tddy_workflow::ids::GoalId;
use tddy_workflow::ids::WorkflowState;
use tddy_workflow::GoalHints;
use tddy_workflow::PermissionHint;

use crate::permissions;
use tddy_workflow_recipes_api::api::artifact_manifest::SessionArtifactManifest;

/// Bug-fix recipe: **`interview`** then **`analyze`** then **`reproduce`** with agent output and clarification.
#[derive(Clone, Debug)]
pub struct BugfixRecipe {
    /// The git the worktree and diff hooks of this recipe run.
    git: GitProgram,
    /// The git plumbing the worktree hooks run through, injected by the wiring.
    plumbing: std::sync::Arc<dyn tddy_git_api::api::GitPlumbing>,
    /// The filesystem port its document reads and hooks go through.
    fs: std::sync::Arc<dyn tddy_fs_contract::Fs>,
}

impl BugfixRecipe {
    /// The recipe running `git` over `fs`, which its hooks and document reads use.
    #[must_use]
    pub fn new(
        git: GitProgram,
        plumbing: std::sync::Arc<dyn tddy_git_api::api::GitPlumbing>,
        fs: std::sync::Arc<dyn tddy_fs_contract::Fs>,
    ) -> Self {
        Self { git, plumbing, fs }
    }
}

impl WorkflowRecipe for BugfixRecipe {
    fn name(&self) -> &str {
        "bugfix"
    }

    fn build_graph(
        &self,
        backend: Arc<dyn CodingBackend>,
        fs: Arc<dyn tddy_fs_contract::Fs>,
    ) -> Graph {
        log::debug!("[bugfix recipe] build_graph: interview → analyze → reproduce → end");
        let recipe: Arc<dyn WorkflowRecipe> = Arc::new(self.clone());
        let interview = Arc::new(BackendInvokeTask::from_recipe(
            "interview",
            GoalId::new("interview"),
            recipe.clone(),
            backend.clone(),
            fs.clone(),
        ));
        let analyze = Arc::new(BackendInvokeTask::from_recipe(
            "analyze",
            GoalId::new("analyze"),
            recipe.clone(),
            backend.clone(),
            fs.clone(),
        ));
        let reproduce = Arc::new(BackendInvokeTask::from_recipe(
            "reproduce",
            GoalId::new("reproduce"),
            recipe,
            backend,
            fs.clone(),
        ));
        let end = Arc::new(EndTask::new("end"));

        GraphBuilder::new("bugfix")
            .add_task(interview)
            .add_task(analyze)
            .add_task(reproduce)
            .add_task(end)
            .add_edge("interview", "analyze")
            .add_edge("analyze", "reproduce")
            .add_edge("reproduce", "end")
            .build()
    }

    fn create_hooks(&self, event_tx: Option<WorkflowEventSender>) -> Arc<dyn RunnerHooks> {
        Arc::new(BugfixWorkflowHooks::new(
            self.git.clone(),
            std::sync::Arc::clone(&self.plumbing),
            event_tx,
            self.fs.clone(),
        ))
    }

    fn goal_hints(&self, goal_id: &GoalId) -> Option<GoalHints> {
        match goal_id.as_str() {
            "interview" => Some(GoalHints {
                display_name: "Interview".to_string(),
                permission: PermissionHint::ReadOnly,
                allowed_tools: permissions::plan_allowlist(),
                default_model: None,
                agent_output: true,
                agent_cli_plan_mode: false,
                claude_nonzero_exit_ok_if_structured_response: false,
            }),
            "analyze" => {
                log::debug!("[bugfix recipe] goal_hints(analyze)");
                Some(GoalHints {
                    display_name: "Analyze".to_string(),
                    permission: PermissionHint::ReadOnly,
                    allowed_tools: vec![],
                    default_model: None,
                    agent_output: true,
                    agent_cli_plan_mode: false,
                    claude_nonzero_exit_ok_if_structured_response: false,
                })
            }
            "reproduce" => Some(GoalHints {
                display_name: "Reproduce".to_string(),
                permission: PermissionHint::ReadOnly,
                allowed_tools: vec![],
                default_model: None,
                agent_output: true,
                agent_cli_plan_mode: false,
                claude_nonzero_exit_ok_if_structured_response: false,
            }),
            _ => None,
        }
    }

    fn goal_ids(&self) -> Vec<GoalId> {
        vec![
            GoalId::new("interview"),
            GoalId::new("analyze"),
            GoalId::new("reproduce"),
        ]
    }

    fn submit_key(&self, goal_id: &GoalId) -> GoalId {
        goal_id.clone()
    }

    /// Resume goal for persisted [`WorkflowState`].
    ///
    /// Resume mapping extended for **interview** states (analogous to [`crate::tdd::TddRecipe`]).
    /// Legacy sessions without interview states still resume sensibly: **`Analyzing`** → **analyze**,
    /// **`Reproducing`** → **reproduce**; unknown non-failed states default to **analyze** (prior behavior).
    fn next_goal_for_state(&self, state: &WorkflowState) -> Option<GoalId> {
        match state.as_str() {
            "Failed" => None,
            "Reproducing" => Some(GoalId::new("reproduce")),
            "Interviewed" | "Analyzing" => Some(GoalId::new("analyze")),
            "Init" | "Interview" | "Interviewing" => Some(GoalId::new("interview")),
            _ => Some(GoalId::new("analyze")),
        }
    }

    fn status_for_state(&self, state: &WorkflowState) -> &'static str {
        match state.as_str() {
            "Failed" => "Failed",
            "Interviewing" => "Interviewing",
            "Interviewed" => "Interviewed",
            "Analyzing" => "Analyzing",
            "Reproducing" => "Reproducing",
            _ => "Active",
        }
    }

    fn initial_state(&self) -> WorkflowState {
        log::debug!(
            "[bugfix recipe] initial_state = Interview (interview-first, TddRecipe-aligned)"
        );
        WorkflowState::new("Interview")
    }

    fn start_goal(&self) -> GoalId {
        log::debug!("[bugfix recipe] start_goal = interview");
        GoalId::new("interview")
    }

    fn plan_refinement_goal(&self) -> GoalId {
        GoalId::new("analyze")
    }

    fn host_clarification_gate_after_no_submit_turn(
        &self,
        goal_id: &GoalId,
        context: &Context,
    ) -> Option<Vec<ClarificationQuestion>> {
        log::debug!(
            "[bugfix recipe] host_clarification_gate_after_no_submit_turn goal={}",
            goal_id.as_str()
        );
        interview::host_gate_bugfix_interview_recovery_after_no_submit(goal_id, context)
    }

    fn default_models(&self) -> BTreeMap<GoalId, String> {
        BTreeMap::new()
    }

    fn goal_requires_session_dir(&self, _goal_id: &GoalId) -> bool {
        false
    }

    fn uses_primary_session_document(&self) -> bool {
        false
    }

    fn read_primary_session_document_utf8(&self, session_dir: &Path) -> Option<String> {
        self.primary_document_basename()
            .and_then(|b| crate::read_session_artifact_utf8_on(&*self.fs, session_dir, &b))
    }

    fn goal_requires_tddy_tools_submit(&self, goal_id: &GoalId) -> bool {
        matches!(goal_id.as_str(), "analyze")
    }

    fn plain_goal_cli_output(
        &self,
        _goal_id: &GoalId,
        output: Option<&str>,
        session_dir: &Path,
    ) -> Result<(), String> {
        if let Some(o) = output {
            println!("{}", o);
        }
        println!("\nSession dir: {}", session_dir.display());
        Ok(())
    }
}

impl SessionArtifactManifest for BugfixRecipe {
    fn known_artifacts(&self) -> &[(&'static str, &'static str)] {
        &[
            ("fix_plan", "fix-plan.md"),
            ("exploration", "exploration.md"),
        ]
    }

    fn default_artifacts(&self) -> BTreeMap<String, String> {
        let mut a = BTreeMap::new();
        a.insert("fix_plan".to_string(), "fix-plan.md".to_string());
        a
    }

    fn primary_document_basename(&self) -> Option<String> {
        Some("fix-plan.md".to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use tddy_core::backend::StubBackend;
    use tddy_graph::context::Context;
    use tddy_workflow::ids::WorkflowState;
    use tddy_workflow_engine_api::api::WorkflowRecipe;

    /// Graph: `interview` → `analyze` → `reproduce` → `end`.
    #[test]
    fn bugfix_graph_orders_analyze_before_reproduce() {
        // Given
        let backend = Arc::new(StubBackend::new());
        let recipe = BugfixRecipe::new(
            tddy_workspace_bins::git_stub::git_program(),
            tddy_git_testing::no_git_plumbing(),
            tddy_fs_testing::disk_fs(),
        );
        let graph = recipe.build_graph(backend, tddy_fs_testing::disk_fs());
        let ctx = Context::new();

        // When / Then
        assert_eq!(
            graph.next_task_id("interview", &ctx),
            Some("analyze".to_string()),
            "edge interview → analyze"
        );
        assert_eq!(
            graph.next_task_id("analyze", &ctx),
            Some("reproduce".to_string()),
            "edge analyze → reproduce"
        );
        assert_eq!(
            graph.next_task_id("reproduce", &ctx),
            Some("end".to_string()),
            "edge reproduce → end"
        );
        assert_eq!(
            recipe.status_for_state(&WorkflowState::new("Analyzing")),
            "Analyzing",
            "PRD: presenter distinguishes analyzing vs reproducing"
        );
    }

    #[test]
    fn bugfix_recipe_is_valid_plugin() {
        // Given
        let r: std::sync::Arc<dyn WorkflowRecipe> = std::sync::Arc::new(BugfixRecipe::new(
            tddy_workspace_bins::git_stub::git_program(),
            tddy_git_testing::no_git_plumbing(),
            tddy_fs_testing::disk_fs(),
        ));

        // When / Then
        assert_eq!(r.name(), "bugfix");
        assert_eq!(r.start_goal().as_str(), "interview");
        assert_eq!(r.plan_refinement_goal().as_str(), "analyze");
        let goal_ids = r.goal_ids();
        let ids: Vec<&str> = goal_ids.iter().map(|g| g.as_str()).collect();
        assert!(
            ids.contains(&"interview") && ids.contains(&"analyze") && ids.contains(&"reproduce"),
            "goal_ids must include interview, analyze, reproduce: {:?}",
            ids
        );
        assert_eq!(
            r.status_for_state(&WorkflowState::new("Reproducing")),
            "Reproducing",
            "PRD: status_for_state must label reproduce phase"
        );
    }

    #[test]
    fn bugfix_reproduce_does_not_require_tddy_tools_submit() {
        // Given
        let r = BugfixRecipe::new(
            tddy_workspace_bins::git_stub::git_program(),
            tddy_git_testing::no_git_plumbing(),
            tddy_fs_testing::disk_fs(),
        );

        // When / Then
        assert!(
            !r.goal_requires_tddy_tools_submit(&GoalId::new("reproduce")),
            "reproduce goal should not require tddy-tools submit in demo"
        );
    }
}

#[cfg(test)]
mod exploration_artifact_tests {
    use super::BugfixRecipe;
    use tddy_workflow_recipes_api::api::artifact_manifest::SessionArtifactManifest;

    #[test]
    fn bugfix_manifest_registers_the_exploration_artifact() {
        // Given
        let recipe = BugfixRecipe::new(
            tddy_workspace_bins::git_stub::git_program(),
            tddy_git_testing::no_git_plumbing(),
            tddy_fs_testing::disk_fs(),
        );

        // When / Then
        assert!(
            recipe
                .known_artifacts()
                .contains(&("exploration", "exploration.md")),
            "BugfixRecipe known_artifacts must register exploration.md; got {:?}",
            recipe.known_artifacts()
        );
    }
}
