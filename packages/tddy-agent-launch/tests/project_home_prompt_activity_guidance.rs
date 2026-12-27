//! The orchestrator role prompt names the `activity` watch kind and its filters, so an
//! orchestrator follows a child that cannot message by its report lines instead of polling; it
//! assumes the operator reads only the orchestrator, so every operator wait is named in its own
//! replies; and its goal is each stack ready to merge to master fastest, blockers at P0.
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
fn the_prompt_assumes_the_operator_is_only_in_the_orchestrator_session() {
    assert!(
        PROMPT.contains("The operator is only in this session")
            && PROMPT.contains("No child relies on the operator reading its view"),
        "the role prompt never says the operator reads only the orchestrator, not its children"
    );
}

#[test]
fn the_prompt_names_every_operator_wait_in_the_orchestrators_own_replies() {
    assert!(
        PROMPT.contains("Waiting on you")
            && PROMPT.contains("what to do")
            && PROMPT.contains("where to do it"),
        "the role prompt never has the orchestrator list, in its own replies, each item waiting on the operator with what to do and where"
    );
}

#[test]
fn the_prompt_no_longer_hands_a_childs_operator_question_to_the_childs_own_view() {
    assert!(
        !PROMPT.contains("do not relay it") && !PROMPT.contains("answer it in that session's own"),
        "the role prompt still sends the operator to a child's own view to answer its question"
    );
}

#[test]
fn the_prompt_makes_merge_ready_stacks_the_goal_and_their_blockers_p0() {
    assert!(
        PROMPT.contains("ready to merge to master in the shortest possible time"),
        "the role prompt never makes getting each stack ready to merge to master fastest the goal"
    );
    assert!(
        PROMPT.contains("P0"),
        "the role prompt never handles a blocker on a stack's path to master at P0"
    );
}

#[test]
fn the_prompt_has_children_decide_instead_of_waiting_for_operator_approval() {
    assert!(
        PROMPT.contains("No approval gates") && PROMPT.contains("## Decisions"),
        "the role prompt never tells the orchestrator that children decide and record it in the PR instead of waiting for the operator"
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
fn the_prompt_has_the_orchestrator_land_ready_work_without_operator_approval() {
    assert!(
        PROMPT.contains("no approval needed")
            && PROMPT.contains("`gh pr merge <N> --auto --squash`")
            && PROMPT.contains("`gh stack merge`"),
        "the role prompt never has the orchestrator land green standalone PRs with gh pr merge and stacks with gh stack merge"
    );
}

#[test]
fn the_prompt_has_the_orchestrator_merge_itself_and_never_on_skipped_checks() {
    assert!(
        !PROMPT.contains("#automerge"),
        "the role prompt names #automerge, a comment only some repositories answer, and whose merges start no run on master"
    );
    assert!(
        PROMPT.contains("wait until its new run has started"),
        "the role prompt never warns that gh pr merge takes the skipped checks of a draft just marked ready as passed"
    );
}
