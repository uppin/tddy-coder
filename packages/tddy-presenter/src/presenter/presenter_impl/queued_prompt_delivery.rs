//! What happens to a prompt queued while the agent is still answering, once the workflow waits for
//! the next turn instead of completing — the chat recipes never complete, so the wait is the only
//! moment their queue can be emptied.

use std::sync::mpsc::{self, Receiver};
use std::sync::Arc;

use super::*;
use crate::presenter::intent::UserIntent;
use crate::presenter::state::AppMode;
use crate::{ClarificationQuestion, QuestionOption, WorkflowRecipe};

/// A presenter whose workflow is running, and the channel its workflow thread reads answers from.
fn a_presenter_with_a_running_workflow() -> (Presenter, Receiver<String>) {
    let dir = tempfile::tempdir().expect("create a session directory");
    let mut presenter = Presenter::new(
        "agent",
        "model",
        Arc::new(crate::presenter::presenter_test_recipe::EmptyPresenterTestRecipe)
            as Arc<dyn WorkflowRecipe>,
        dir.path().to_path_buf(),
        crate::test_support::a_workflow_host(),
    );
    let (answer_tx, answers) = mpsc::channel();
    presenter.workflow.answer_tx = Some(answer_tx);
    presenter.state.mode = AppMode::Running;
    (presenter, answers)
}

fn the_operator_sends(presenter: &mut Presenter, prompt: &str) {
    presenter.handle_intent(UserIntent::QueuePrompt(prompt.to_string()));
}

fn the_workflow_asks(presenter: &mut Presenter, questions: Vec<ClarificationQuestion>) {
    let (tx, rx) = mpsc::channel();
    tx.send(WorkflowEvent::ClarificationNeeded { questions })
        .expect("the presenter holds the receiver");
    presenter.workflow.event_rx = Some(rx);
    presenter.poll_workflow();
}

fn the_workflow_waits_for_the_next_turn(presenter: &mut Presenter) {
    the_workflow_asks(presenter, Vec::new());
}

fn as_a_queued_instruction(prompt: &str) -> String {
    format!("{QUEUED_INSTRUCTION_PREFIX}{prompt}")
}

fn a_question_with_options() -> ClarificationQuestion {
    ClarificationQuestion {
        header: "Scope".to_string(),
        question: "Which part?".to_string(),
        options: vec![QuestionOption {
            label: "All of it".to_string(),
            description: String::new(),
        }],
        multi_select: false,
        allow_other: false,
    }
}

#[test]
fn a_prompt_sent_while_the_agent_answers_starts_the_next_turn() {
    // Given a prompt sent before the workflow began to wait
    let (mut presenter, answers) = a_presenter_with_a_running_workflow();
    the_operator_sends(&mut presenter, "Second question");

    // When the agent's turn ends
    the_workflow_waits_for_the_next_turn(&mut presenter);

    // Then the workflow receives the prompt, and it has left the queue
    assert_eq!(
        answers.try_recv(),
        Ok(as_a_queued_instruction("Second question"))
    );
    assert_eq!(presenter.state().inbox, Vec::<String>::new());
}

#[test]
fn queued_prompts_are_delivered_one_per_turn_in_the_order_they_were_sent() {
    // Given two prompts sent during one turn
    let (mut presenter, answers) = a_presenter_with_a_running_workflow();
    the_operator_sends(&mut presenter, "Second question");
    the_operator_sends(&mut presenter, "Third question");

    // When that turn ends
    the_workflow_waits_for_the_next_turn(&mut presenter);

    // Then only the older one is delivered
    let delivered: Vec<String> = answers.try_iter().collect();
    assert_eq!(delivered, vec![as_a_queued_instruction("Second question")]);
    assert_eq!(presenter.state().inbox, vec!["Third question".to_string()]);

    // When the turn it started ends as well
    the_workflow_waits_for_the_next_turn(&mut presenter);

    // Then the newer one follows
    let delivered: Vec<String> = answers.try_iter().collect();
    assert_eq!(delivered, vec![as_a_queued_instruction("Third question")]);
    assert_eq!(presenter.state().inbox, Vec::<String>::new());
}

#[test]
fn a_prompt_sent_during_a_turn_the_queue_started_keeps_its_place_behind_the_queue() {
    // Given a turn started by the first of two queued prompts
    let (mut presenter, answers) = a_presenter_with_a_running_workflow();
    the_operator_sends(&mut presenter, "Second question");
    the_operator_sends(&mut presenter, "Third question");
    the_workflow_waits_for_the_next_turn(&mut presenter);
    let _second = answers.try_recv();

    // When another prompt is sent during that turn
    the_operator_sends(&mut presenter, "Fourth question");

    // Then it waits behind the prompt that was sent before it
    assert_eq!(answers.try_recv(), Err(mpsc::TryRecvError::Empty));
    assert_eq!(
        presenter.state().inbox,
        vec!["Third question".to_string(), "Fourth question".to_string()]
    );
}

#[test]
fn a_queued_prompt_does_not_answer_a_question_with_options() {
    // Given a queued prompt
    let (mut presenter, answers) = a_presenter_with_a_running_workflow();
    the_operator_sends(&mut presenter, "Second question");

    // When the workflow asks the operator to choose
    the_workflow_asks(&mut presenter, vec![a_question_with_options()]);

    // Then the question is shown and the prompt stays queued
    assert!(matches!(presenter.state().mode, AppMode::Select { .. }));
    assert_eq!(answers.try_recv(), Err(mpsc::TryRecvError::Empty));
    assert_eq!(presenter.state().inbox, vec!["Second question".to_string()]);
}
