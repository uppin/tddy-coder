//! The orchestrator's role prompt (`#orchestra` 9/9): who it is, that coding goes through tddy
//! sessions it follows, that its children report back, and every tool it is offered.
//!
//! Feature doc: docs/ft/daemon/project-concept.md § Role prompt.

use pretty_assertions::assert_eq;

use super::project_home_prompt;

const MAIN: &str = "project-home";
const ORCHESTRATOR: &str = "orchestrator";

fn first_line(prompt: &str) -> &str {
    prompt
        .lines()
        .find(|l| !l.trim().is_empty())
        .unwrap_or_default()
}

#[test]
fn an_orchestrators_prompt_opens_as_an_orchestrator_and_mains_as_main() {
    // When
    let (orchestrator, main) = (project_home_prompt(ORCHESTRATOR), project_home_prompt(MAIN));

    // Then
    assert!(
        first_line(&orchestrator).contains("orchestrator"),
        "{orchestrator}"
    );
    assert!(
        !first_line(&orchestrator).contains("main session"),
        "{orchestrator}"
    );
    assert!(first_line(&main).contains("main session"), "{main}");
}

#[test]
fn the_prompt_sends_coding_work_through_sessions_it_starts_and_follows() {
    // When
    let prompt = project_home_prompt(ORCHESTRATOR);

    // Then it says to start a session for coding and to follow it with watches until it ends
    for needed in [
        "StartSession",
        "CreateSessionWatch",
        "WaitSessionWatchEvents",
        "ReadSessionTranscript",
    ] {
        assert!(prompt.contains(needed), "the prompt does not name {needed}");
    }
}

#[test]
fn the_prompt_waits_for_watch_events_and_opts_into_the_idle_wake_only_when_needed() {
    // When
    let prompt = project_home_prompt(ORCHESTRATOR);

    // Then it says to wait with WaitSessionWatchEvents or a monitor, with a window and a count,
    // and that a watch wakes it only when it sets wake_when_idle
    for needed in [
        "WaitSessionWatchEvents",
        "tddy-tools monitor",
        "max_events",
        "timeout_ms",
        "wake_when_idle",
    ] {
        assert!(prompt.contains(needed), "the prompt does not name {needed}");
    }
}

#[test]
fn the_prompt_has_children_report_progress_and_status_over_their_back_channel() {
    // When
    let prompt = project_home_prompt(ORCHESTRATOR);

    // Then
    assert!(
        prompt.contains("progress") && prompt.contains("status") && prompt.contains("back channel"),
        "{prompt}"
    );
}

#[test]
fn the_prompt_checks_the_base_before_work_and_reads_trunk_activities() {
    // When
    let prompt = project_home_prompt(ORCHESTRATOR);

    // Then
    for needed in ["CheckBaseFreshness", "RefreshHome", "trunk_commit"] {
        assert!(prompt.contains(needed), "the prompt does not name {needed}");
    }
}

#[test]
fn every_tool_the_orchestrator_is_offered_is_named_in_its_prompt() {
    // Given every tool an orchestrator-role session is offered
    let prompt = project_home_prompt(ORCHESTRATOR);

    // When the prompt is searched for each
    let unnamed: Vec<String> = tddy_tool_engine::project_home_tools::project_home_offered_catalog()
        .into_iter()
        .map(|tool| tool.name)
        .filter(|name| !prompt.contains(name.as_str()))
        .collect();

    // Then none is missing
    assert_eq!(unnamed, Vec::<String>::new());
}

#[test]
fn the_prompt_starts_sessions_from_work_items_and_keeps_them_current() {
    // When
    let prompt = project_home_prompt(ORCHESTRATOR);

    // Then
    for needed in [
        "source of truth",
        "work_item_spawn_session",
        "work_queue_parent",
        "work_item_id",
        "work_item_assign_pr",
        "work_item_set_status",
        ".agents/skills/",
        "invalid reference",
        "acknowledged",
        "tddy-tools send",
        "--host",
        "overdue",
        "Match the model to the task",
        "Follow sessions without interrupting",
        "ReadProjectNotifications",
        "Chain-watch",
        "in the background",
        "Never keep an operator prompt waiting",
        "next_ack_seq",
        "stream_id",
        "next_cursor",
        "Keep the queue moving",
        "Flywheel",
        "priority order",
        "RefreshWorktreeDiskUsage",
        "Never delete another",
        "Disk check first",
        "Clean up on finish",
        "ListWorktrees",
    ] {
        assert!(prompt.contains(needed), "the prompt does not name {needed}");
    }
}
