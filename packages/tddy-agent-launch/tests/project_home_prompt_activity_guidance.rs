//! The orchestrator role prompt names the `activity` watch kind and its filters, so an
//! orchestrator follows a child that cannot message by its report lines instead of polling.
//!
//! Feature: docs/ft/daemon/project-concept.md#watching-sessions

const PROMPT: &str = include_str!("../src/project_home_prompt.md");

#[test]
fn the_prompt_names_the_activity_watch_kind() {
    assert!(
        PROMPT.contains("`activity`"),
        "the role prompt never names the `activity` watch kind"
    );
}

#[test]
fn the_prompt_tells_the_orchestrator_to_wait_on_report_lines_of_a_child_that_cannot_message() {
    assert!(
        PROMPT.contains("^REPORT:"),
        "the role prompt never shows an activity text filter on REPORT: lines"
    );
}

#[test]
fn the_prompt_names_every_activity_filter() {
    for filter in ["tool_names", "statuses", "text", "paths"] {
        assert!(
            PROMPT.contains(&format!("`{filter}`")),
            "the role prompt never names the activity filter `{filter}`"
        );
    }
}

#[test]
fn the_prompt_forbids_relaying_a_childs_operator_question() {
    assert!(
        PROMPT.contains("do not relay it") && PROMPT.contains("answer it in that session's own"),
        "the role prompt never tells the orchestrator to hand a child's operator question off instead of relaying it"
    );
}
