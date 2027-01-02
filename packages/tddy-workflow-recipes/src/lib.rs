//! Workflow recipes (TDD, bug-fix, …) for tddy-coder.

// The interface: the `tddy_workflow_recipes_api` crate, built from the `api/` directory beside
// this file. The implementation depends on it and re-exports it.
pub use tddy_workflow_recipes_api::api;

pub mod approval_policy;
pub mod bugfix;
pub mod context_header;
pub mod feature_start_slash;
pub mod free_prompting;
pub mod github_pr_tools;
pub mod goal_model;
pub mod goal_reports;
pub mod grill_me;
pub mod merge_pr;
pub mod parser;
pub mod permissions;
pub mod recipe_resolve;
pub mod review;
pub mod schema;
pub mod schema_manifest;
pub mod schema_pipeline;
pub mod session_artifact_manifest;
pub mod session_demo_plans;
pub mod session_dir_relocation;
pub mod source_path;
pub mod tdd;
pub mod tdd_small;
#[cfg(test)]
mod test_support;
pub mod writer;

pub use bugfix::BugfixRecipe;
pub use feature_start_slash::{
    feature_slash_menu_start_command_labels,
    next_session_recipe_cli_name_after_start_slash_structured_workflow_complete,
    parse_feature_start_slash_line,
};
pub use free_prompting::FreePromptingRecipe;
pub use grill_me::GrillMeRecipe;
pub use merge_pr::merge_pr_github_tools_awareness_line;
pub use merge_pr::MergePrRecipe;
pub use parser::{
    parse_acceptance_tests_response, parse_analyze_response, parse_demo_response,
    parse_evaluate_response, parse_green_response, parse_planning_response_on,
    parse_planning_response_with_base_on, parse_red_response, parse_refactor_response,
    parse_update_docs_response, parse_validate_subagents_response,
    validate_red_marker_source_paths, AcceptanceTestInfo, AcceptanceTestsOutput, AnalyzeOutput,
    DemoOutput, DemoPlan, DemoResults, DemoStep, EvaluateAffectedTest, EvaluateBuildResult,
    EvaluateChangedFile, EvaluateChangesetSync, EvaluateFileAnalyzed, EvaluateIssue,
    EvaluateOutput, EvaluateTestImpact, GreenOutput, GreenTestResult, ImplementationInfo,
    MarkerInfo, MarkerResult, PlanningOutput, RedOutput, RedTestInfo, RefactorOutput, SkeletonInfo,
    UpdateDocsOutput, ValidateSubagentsOutput,
};
pub use permissions::{
    acceptance_tests_allowlist, demo_allowlist, evaluate_allowlist, green_allowlist,
    plan_allowlist, red_allowlist, refactor_allowlist, update_docs_allowlist,
    validate_subagents_allowlist,
};
pub use recipe_resolve::{
    resolve_workflow_recipe_from_cli_name, unknown_workflow_recipe_error,
    workflow_recipe_and_manifest_from_cli_name, WorkflowRecipeAndManifest,
};
pub use review::ReviewRecipe;
pub use session_artifact_manifest::SessionArtifactManifest;
pub use tdd::{PlanTask, TddRecipe, TddWorkflowHooks};
pub use tdd_small::{
    build_tdd_small_workflow_graph, merged_red_system_prompt, parse_post_green_review_response,
    tdd_small_github_pr_tools_awareness_sentence, PostGreenReviewOutput, TddSmallRecipe,
    TddSmallWorkflowHooks,
};
pub use writer::{
    create_session_dir_in_on, create_session_dir_under_on, create_session_dir_with_id_on,
    default_tddy_data_dir, read_impl_session_file_on, read_session_file_on, slugify_directory_name,
    update_acceptance_tests_file_on, update_progress_file_on, write_acceptance_tests_file_on,
    write_artifacts_on, write_demo_plan_file_on, write_demo_results_file_on,
    write_evaluation_report_on, write_impl_session_file_on, write_progress_file_on,
    write_red_output_file_on, write_session_file_on, SESSIONS_SUBDIR,
};

pub(crate) fn resolve_session_artifact_on(
    fs: &dyn tddy_fs_contract::Fs,
    session_dir: &std::path::Path,
    basename: &str,
) -> Option<std::path::PathBuf> {
    tddy_fs_contract::first_existing_file(
        fs,
        tddy_workflow::session_artifact_candidates(session_dir, basename),
    )
}

pub(crate) fn read_session_artifact_utf8_on(
    fs: &dyn tddy_fs_contract::Fs,
    session_dir: &std::path::Path,
    basename: &str,
) -> Option<String> {
    resolve_session_artifact_on(fs, session_dir, basename).and_then(|p| fs.read_to_string(&p).ok())
}
