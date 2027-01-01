//! Questions to the operator and their answers (`#queue-truth` 9/12): what an answer may name, and
//! how a decision reads in its PR body's `## Decisions`.

use tddy_changeset_format::changeset::{ItemDecision, OperatorQuestion, QuestionOption};

/// The signal an item shows while a question to the operator is open.
pub const OPERATOR_WAITING_KEY: &str = "operator.waiting";

/// The PR body heading decisions are kept under.
pub const DECISIONS_HEADING: &str = "## Decisions";

/// Why an answer was refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AnswerRefusal {
    NoOpenQuestion,
    UnknownOption(String),
}

impl std::fmt::Display for AnswerRefusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NoOpenQuestion => write!(f, "the item has no open question"),
            Self::UnknownOption(id) => write!(f, "`{id}` is not one of the options offered"),
        }
    }
}

/// The option `option_id` names among `question`'s, or why not.
pub fn chosen_option<'q>(
    question: Option<&'q OperatorQuestion>,
    option_id: &str,
) -> Result<&'q QuestionOption, AnswerRefusal> {
    // TODO(operator-decisions): implement
    let _ = (question, option_id);
    Err(AnswerRefusal::NoOpenQuestion)
}

/// `body` with `decision` appended under [`DECISIONS_HEADING`], the section created at the end when
/// the body has none; every other line of the body is kept as it was.
pub fn with_decision(body: &str, decision: &ItemDecision) -> String {
    // TODO(operator-decisions): implement
    let _ = decision;
    body.to_string()
}
