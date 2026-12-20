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

#[test]
fn the_prompt_pins_each_agent_to_its_model_family() {
    for pinned in [
        "Claude models (Opus, Sonnet, Haiku, Fable) run only in Claude Code sessions (`claude-cli`)",
        "GPT models run only in Codex sessions (`codex-cli`)",
        "run only GLM (`glm-5p3-flash`",
    ] {
        assert!(
            PROMPT.contains(pinned),
            "the role prompt never pins an agent to its model family: {pinned}"
        );
    }
}

#[test]
fn the_prompt_has_the_orchestrator_ask_when_the_model_is_unspecified_and_verify_the_started_one() {
    assert!(
        PROMPT.contains("ask the operator before you start")
            && PROMPT.contains("never fall back to another model"),
        "the role prompt never tells the orchestrator to ask instead of falling back to another model"
    );
    assert!(
        PROMPT.contains("status bar"),
        "the role prompt never tells the orchestrator to verify the started session's model on its status bar"
    );
}

#[test]
fn the_prompt_ends_every_status_update_with_the_stuck_sessions() {
    for pinned in [
        "End every periodic status update with the stuck sessions",
        "one line per session",
        "Put nothing after them",
        "in that session's own view",
        "No sessions are stuck or waiting for you.",
    ] {
        assert!(
            PROMPT.contains(pinned),
            "the role prompt never tells the orchestrator to end status updates with stuck sessions: {pinned}"
        );
    }
}
