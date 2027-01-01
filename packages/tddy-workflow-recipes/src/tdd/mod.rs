//! Shipped **TDD product workflow** (PRD/plan approval, red/green, demo branching, docs) — not generic engine glue.
//! Orchestration lives here; `tddy-core` stays recipe-neutral.

pub mod graph;
pub mod hooks;
pub(crate) mod hooks_common;
pub mod interview;
pub mod plan_task;
pub(crate) mod session_dir_resolve;

pub use hooks::TddWorkflowHooks;
pub use plan_task::PlanTask;
mod acceptance_tests;
mod demo;
mod evaluate;
pub(crate) mod green;
mod plain_cli_output;
mod planning;
pub mod red;
pub(crate) mod refactor;
pub(crate) mod update_docs;
mod validate_subagents;

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;
use tddy_git_exec_contract::GitProgram;

use tddy_core::backend::CodingBackend;
use tddy_core::workflow::recipe::{WorkflowEventSender, WorkflowRecipe};
use tddy_graph::graph::Graph;
use tddy_graph::hooks::RunnerHooks;
use tddy_workflow::ids::GoalId;
use tddy_workflow::ids::WorkflowState;
use tddy_workflow::GoalHints;
use tddy_workflow::PermissionHint;
use tddy_workflow_recipes_api::api::artifact_manifest::SessionArtifactManifest;

/// Default TDD workflow (feature development with plan → acceptance tests → red/green → …).
#[derive(Clone, Debug)]
pub struct TddRecipe {
    /// The git the worktree and diff hooks of this recipe run.
    git: GitProgram,
    /// The git plumbing the worktree hooks run through, injected by the wiring.
    plumbing: std::sync::Arc<dyn tddy_git_api::api::GitPlumbing>,
    /// The filesystem port its document reads and hooks go through.
    fs: std::sync::Arc<dyn tddy_fs_contract::Fs>,
}

impl TddRecipe {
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

impl TddRecipe {
    /// Human-readable goal label (matches former `Goal` display / CLI UX).
    fn display_name_for_goal(goal_id: &str) -> &'static str {
        match goal_id {
            "interview" => "Interview",
            "plan" => "Plan",
            "acceptance-tests" => "Acceptance tests",
            "red" => "Red",
            "green" => "Green",
            "demo" => "Demo",
            "evaluate" => "Evaluate",
            "validate" => "Validate",
            "refactor" => "Refactor",
            "update-docs" => "Update docs",
            _ => "Unknown",
        }
    }

    fn goal_hints_inner(&self, goal_id: &GoalId) -> Option<GoalHints> {
        let tools = |f: fn() -> Vec<String>| f();
        let is_plan = goal_id.as_str() == "plan";
        let (permission, allowed_tools) = match goal_id.as_str() {
            "interview" => (
                PermissionHint::ReadOnly,
                tools(crate::permissions::plan_allowlist),
            ),
            "plan" => (
                PermissionHint::ReadOnly,
                tools(crate::permissions::plan_allowlist),
            ),
            "acceptance-tests" | "red" | "green" => (
                PermissionHint::AcceptEdits,
                tools(crate::permissions::acceptance_tests_allowlist),
            ),
            "demo" => (
                PermissionHint::AcceptEdits,
                tools(crate::permissions::demo_allowlist),
            ),
            "evaluate" => (
                PermissionHint::ReadOnly,
                tools(crate::permissions::evaluate_allowlist),
            ),
            "validate" => (
                PermissionHint::ReadOnly,
                tools(crate::permissions::validate_subagents_allowlist),
            ),
            "refactor" => (
                PermissionHint::AcceptEdits,
                tools(crate::permissions::refactor_allowlist),
            ),
            "update-docs" => (
                PermissionHint::AcceptEdits,
                tools(crate::permissions::update_docs_allowlist),
            ),
            _ => return None,
        };
        Some(GoalHints {
            display_name: Self::display_name_for_goal(goal_id.as_str()).to_string(),
            permission,
            allowed_tools,
            default_model: None,
            agent_output: matches!(
                goal_id.as_str(),
                "interview" | "green" | "red" | "acceptance-tests" | "demo"
            ),
            agent_cli_plan_mode: is_plan,
            claude_nonzero_exit_ok_if_structured_response: is_plan,
        })
    }

    fn next_goal_for_state_inner(&self, state: &WorkflowState) -> Option<GoalId> {
        match state.as_str() {
            "Init" | "Interview" | "Interviewing" => Some(GoalId::new("interview")),
            "Interviewed" | "Planning" => Some(GoalId::new("plan")),
            "Planned" | "AcceptanceTesting" => Some(GoalId::new("acceptance-tests")),
            "AcceptanceTestsReady" | "RedTesting" => Some(GoalId::new("red")),
            "RedTestsReady" | "GreenImplementing" => Some(GoalId::new("green")),
            "GreenComplete" | "DemoRunning" => Some(GoalId::new("demo")),
            "DemoComplete" | "Evaluating" => Some(GoalId::new("evaluate")),
            "Evaluated" | "Validating" => Some(GoalId::new("validate")),
            "ValidateComplete" | "ValidateRefactorComplete" | "Refactoring" => {
                Some(GoalId::new("refactor"))
            }
            "RefactorComplete" | "UpdatingDocs" => Some(GoalId::new("update-docs")),
            "DocsUpdated" | "Failed" => None,
            _ => Some(GoalId::new("interview")),
        }
    }

    fn status_for_state_inner(&self, state: &WorkflowState) -> &'static str {
        match state.as_str() {
            "Init" | "Interview" | "Planned" | "AcceptanceTestsReady" | "RedTestsReady" => "Active",
            "GreenComplete"
            | "DemoComplete"
            | "Evaluated"
            | "ValidateComplete"
            | "ValidateRefactorComplete"
            | "RefactorComplete"
            | "DocsUpdated" => "Completed",
            "Failed" => "Failed",
            _ => "Active",
        }
    }
}

impl WorkflowRecipe for TddRecipe {
    fn name(&self) -> &str {
        "tdd"
    }

    fn build_graph(
        &self,
        backend: Arc<dyn CodingBackend>,
        fs: Arc<dyn tddy_fs_contract::Fs>,
    ) -> Graph {
        let recipe: Arc<dyn WorkflowRecipe> = Arc::new(self.clone());
        graph::build_full_tdd_workflow_graph(backend, recipe, fs)
    }

    fn create_hooks(&self, event_tx: Option<WorkflowEventSender>) -> Arc<dyn RunnerHooks> {
        let recipe: Arc<dyn WorkflowRecipe> = Arc::new(self.clone());
        let manifest: Arc<dyn SessionArtifactManifest> = Arc::new(self.clone());
        Arc::new(hooks::TddWorkflowHooks::with_event_tx_optional(
            self.git.clone(),
            std::sync::Arc::clone(&self.plumbing),
            recipe,
            manifest,
            event_tx,
            self.fs.clone(),
        ))
    }

    fn goal_hints(&self, goal_id: &GoalId) -> Option<GoalHints> {
        self.goal_hints_inner(goal_id)
    }

    fn goal_ids(&self) -> Vec<GoalId> {
        [
            "interview",
            "plan",
            "acceptance-tests",
            "red",
            "green",
            "demo",
            "evaluate",
            "validate",
            "refactor",
            "update-docs",
        ]
        .into_iter()
        .map(GoalId::new)
        .collect()
    }

    fn submit_key(&self, goal_id: &GoalId) -> GoalId {
        if goal_id.as_str() == "evaluate" {
            GoalId::new("evaluate-changes")
        } else {
            goal_id.clone()
        }
    }

    fn goal_instructions(&self, goal_id: &GoalId) -> String {
        // Agent-driven orchestration: return the same static per-goal instructions the
        // engine-driven path sets as `system_prompt` in the `before_<goal>` hooks. Dynamic
        // context (PRD, acceptance tests) is already in the single chat session, so only the
        // static instruction text is handed back on transition.
        match goal_id.as_str() {
            "interview" => interview::system_prompt(),
            "plan" => planning::system_prompt(),
            "acceptance-tests" => acceptance_tests::system_prompt(),
            "red" => red::system_prompt(),
            // `run_optional_step_x` (demo branch) is not known at transition time; the demo goal
            // itself carries the demo instructions, so exclude the demo addendum here.
            "green" => green::system_prompt(false),
            "demo" => demo::system_prompt(),
            "evaluate" => evaluate::system_prompt(),
            "validate" => validate_subagents::system_prompt(),
            "refactor" => refactor::system_prompt(),
            "update-docs" => update_docs::system_prompt(),
            _ => format!("Proceed with the '{}' goal.", goal_id),
        }
    }

    fn next_goal_for_state(&self, state: &WorkflowState) -> Option<GoalId> {
        self.next_goal_for_state_inner(state)
    }

    fn status_for_state(&self, state: &WorkflowState) -> &'static str {
        self.status_for_state_inner(state)
    }

    fn initial_state(&self) -> WorkflowState {
        WorkflowState::new("Interview")
    }

    fn start_goal(&self) -> GoalId {
        GoalId::new("interview")
    }

    fn plan_refinement_goal(&self) -> GoalId {
        GoalId::new("plan")
    }

    fn default_models(&self) -> BTreeMap<GoalId, String> {
        let mut m = BTreeMap::new();
        m.insert(GoalId::new("interview"), "sonnet".to_string());
        m.insert(GoalId::new("plan"), "opus".to_string());
        for g in ["acceptance-tests", "red", "green", "demo"] {
            m.insert(GoalId::new(g), "sonnet".to_string());
        }
        m
    }

    fn goal_requires_tddy_tools_submit(&self, goal_id: &GoalId) -> bool {
        !matches!(goal_id.as_str(), "interview")
    }

    fn skip_failed_resume_transition(
        &self,
        transition_state: &WorkflowState,
        next_goal: &GoalId,
    ) -> bool {
        if next_goal == &self.start_goal() {
            return true;
        }
        transition_state.as_str() == "Planning" && next_goal.as_str() == "plan"
    }

    fn uses_primary_session_document(&self) -> bool {
        true
    }

    fn read_primary_session_document_utf8(&self, session_dir: &Path) -> Option<String> {
        self.primary_document_basename()
            .and_then(|b| crate::read_session_artifact_utf8_on(&*self.fs, session_dir, &b))
    }

    fn goal_requires_session_dir(&self, goal_id: &GoalId) -> bool {
        !matches!(goal_id.as_str(), "plan")
    }

    fn summarize_last_goal_output(&self, raw_output: &str) -> Option<String> {
        use crate::parser::{parse_refactor_response, parse_update_docs_response};
        parse_update_docs_response(raw_output)
            .ok()
            .map(|r| format!("Docs updated: {}", r.docs_updated))
            .or_else(|| {
                parse_refactor_response(raw_output).ok().map(|r| {
                    format!(
                        "Tasks completed: {}\nTests passing: {}",
                        r.tasks_completed, r.tests_passing
                    )
                })
            })
    }

    fn plain_goal_cli_output(
        &self,
        goal_id: &GoalId,
        output: Option<&str>,
        session_dir: &std::path::Path,
    ) -> Result<(), String> {
        plain_cli_output::print_plain_goal_output(goal_id, output, session_dir)
    }
}

impl SessionArtifactManifest for TddRecipe {
    fn known_artifacts(&self) -> &[(&'static str, &'static str)] {
        &[
            ("prd", "PRD.md"),
            ("exploration", "exploration.md"),
            ("acceptance_tests", "acceptance-tests.md"),
            ("progress", "progress.md"),
            ("red_output", "red-output.md"),
            ("evaluation_report", "evaluation-report.md"),
            ("demo_plan", "demo-plan.md"),
            ("demo_results", "demo-results.md"),
            ("validate_tests", "validate-tests-report.md"),
            ("validate_prod_ready", "validate-prod-ready-report.md"),
            ("analyze_clean_code", "analyze-clean-code-report.md"),
            ("refactoring_plan", "refactoring-plan.md"),
            ("update_docs", "update-docs-report.md"),
        ]
    }

    fn default_artifacts(&self) -> BTreeMap<String, String> {
        let mut a = BTreeMap::new();
        a.insert("prd".to_string(), "PRD.md".to_string());
        a.insert(
            "acceptance_tests".to_string(),
            "acceptance-tests.md".to_string(),
        );
        a.insert("red_output".to_string(), "red-output.md".to_string());
        a.insert("progress".to_string(), "progress.md".to_string());
        a.insert("demo_plan".to_string(), "demo-plan.md".to_string());
        a.insert("demo_results".to_string(), "demo-results.md".to_string());
        a.insert(
            "system_prompt_plan".to_string(),
            "system-prompt-plan.md".to_string(),
        );
        a
    }
}

#[cfg(test)]
mod planning_intent_tests {
    use super::TddRecipe;
    use tddy_workflow::ids::GoalId;
    use tddy_workflow_engine_api::api::WorkflowRecipe;

    /// Backends must use [`tddy_core::workflow::recipe::GoalHints::agent_cli_plan_mode`] (not goal id) for vendor plan-mode CLI flags.
    #[test]
    fn agent_cli_plan_mode_is_true_only_for_plan_goal() {
        // Given
        let r = TddRecipe::new(
            tddy_workspace_bins::git_stub::git_program(),
            tddy_git_testing::no_git_plumbing(),
            tddy_fs_testing::disk_fs(),
        );

        // When / Then
        assert!(
            r.goal_hints(&GoalId::new("plan"))
                .unwrap()
                .agent_cli_plan_mode
        );
        assert!(
            !r.goal_hints(&GoalId::new("evaluate"))
                .unwrap()
                .agent_cli_plan_mode
        );
        assert!(
            !r.goal_hints(&GoalId::new("validate"))
                .unwrap()
                .agent_cli_plan_mode
        );
        assert!(
            !r.goal_hints(&GoalId::new("red"))
                .unwrap()
                .agent_cli_plan_mode
        );
        assert!(
            !r.goal_hints(&GoalId::new("interview"))
                .unwrap()
                .agent_cli_plan_mode
        );
    }

    /// The agent-driven orchestration prompt must describe the transition tool, the subagent
    /// go/no-go protocol (`--provisional`), list the goals, and embed the current goal's
    /// instructions — this is how the single-session agent knows how to drive the workflow.
    #[test]
    fn orchestration_system_prompt_describes_transition_and_subagent_protocol() {
        // Given
        let r = TddRecipe::new(
            tddy_workspace_bins::git_stub::git_program(),
            tddy_git_testing::no_git_plumbing(),
            tddy_fs_testing::disk_fs(),
        );
        let current = GoalId::new("interview");

        // When
        let prompt = tddy_core::workflow::orchestration::orchestration_system_prompt(&r, &current);

        // Then
        assert!(prompt.contains("tddy-tools transition"), "prompt: {prompt}");
        assert!(prompt.contains("--provisional"), "prompt: {prompt}");
        assert!(prompt.contains("go/no-go"), "prompt: {prompt}");
        assert!(prompt.contains("red"), "goals list should include red");
        assert!(prompt.contains("green"), "goals list should include green");
        // Embeds the current goal's instructions (same as goal_instructions).
        assert!(
            prompt.contains(&r.goal_instructions(&current)),
            "orchestration prompt must embed current goal instructions"
        );
    }

    /// `goal_instructions` returns the per-goal static instructions (the engine path's
    /// `system_prompt`), not the generic fallback, for a known goal.
    #[test]
    fn goal_instructions_returns_per_goal_static_instructions() {
        let r = TddRecipe::new(
            tddy_workspace_bins::git_stub::git_program(),
            tddy_git_testing::no_git_plumbing(),
            tddy_fs_testing::disk_fs(),
        );
        let red = r.goal_instructions(&GoalId::new("red"));
        assert!(red.contains("Red phase"), "red instructions: {red}");
        assert!(
            !red.starts_with("Proceed with"),
            "should not be the fallback"
        );
    }

    /// Plan refinement (PRD feedback) must target **`plan`**, not the entry **`interview`** step.
    #[test]
    fn plan_refinement_goal_is_plan_not_interview() {
        // Given
        let r = TddRecipe::new(
            tddy_workspace_bins::git_stub::git_program(),
            tddy_git_testing::no_git_plumbing(),
            tddy_fs_testing::disk_fs(),
        );

        // When / Then
        assert_eq!(r.plan_refinement_goal(), GoalId::new("plan"));
        assert_ne!(r.plan_refinement_goal(), r.start_goal());
    }
}

#[cfg(test)]
mod exploration_artifact_tests {
    use super::TddRecipe;
    use tddy_workflow_recipes_api::api::artifact_manifest::SessionArtifactManifest;

    #[test]
    fn tdd_manifest_registers_the_exploration_artifact() {
        // Given
        let recipe = TddRecipe::new(
            tddy_workspace_bins::git_stub::git_program(),
            tddy_git_testing::no_git_plumbing(),
            tddy_fs_testing::disk_fs(),
        );

        // When / Then
        assert!(
            recipe
                .known_artifacts()
                .contains(&("exploration", "exploration.md")),
            "TddRecipe known_artifacts must register exploration.md; got {:?}",
            recipe.known_artifacts()
        );
        assert!(
            recipe
                .context_header_filenames()
                .contains(&"exploration.md"),
            "exploration.md must flow into the context header filenames"
        );
    }
}
