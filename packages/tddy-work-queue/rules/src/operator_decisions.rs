//! Questions to the operator and their answers (`#queue-truth` 9/12): what an answer may name, and
//! how a decision reads in its PR body's `## Decisions`.

use tddy_changeset_format::changeset::{ItemDecision, OperatorQuestion, QuestionOption};

/// The signal an item shows while a question to the operator is open.
pub const OPERATOR_WAITING_KEY: &str = "operator.waiting";

/// The signal an item shows once the operator answered; the next question replaces it.
pub const OPERATOR_ANSWER_KEY: &str = "operator.answer";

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
    let question = question.ok_or(AnswerRefusal::NoOpenQuestion)?;
    question
        .options
        .iter()
        .find(|option| option.id == option_id)
        .ok_or_else(|| AnswerRefusal::UnknownOption(option_id.to_string()))
}

/// `body` with `decision` appended under [`DECISIONS_HEADING`], the section created at the end when
/// the body has none; every other line of the body is kept as it was. A body that already carries
/// the decision's line is returned as it is, so a retried mirror never writes it twice.
pub fn with_decision(body: &str, decision: &ItemDecision) -> String {
    let entry = decision_line(decision);
    if body.lines().any(|line| line == entry) {
        return body.to_string();
    }
    let mut lines: Vec<&str> = body.lines().collect();
    let Some(heading) = lines
        .iter()
        .position(|line| line.trim_end() == DECISIONS_HEADING)
    else {
        return with_new_section(body, &entry);
    };
    let section_end = lines[heading + 1..]
        .iter()
        .position(|line| line.starts_with("## "))
        .map_or(lines.len(), |offset| heading + 1 + offset);
    let mut insert_at = section_end;
    while insert_at > heading + 1 && lines[insert_at - 1].trim().is_empty() {
        insert_at -= 1;
    }
    let mut added = Vec::new();
    if insert_at == heading + 1 {
        added.push("");
    }
    added.push(entry.as_str());
    lines.splice(insert_at..insert_at, added);
    let mut rebuilt = lines.join("\n");
    if body.ends_with('\n') {
        rebuilt.push('\n');
    }
    rebuilt
}

fn with_new_section(body: &str, entry: &str) -> String {
    let kept = body.trim_end_matches('\n');
    if kept.is_empty() {
        return format!("{DECISIONS_HEADING}\n\n{entry}\n");
    }
    format!("{kept}\n\n{DECISIONS_HEADING}\n\n{entry}\n")
}

/// One decision as one line of a PR body's `## Decisions`.
fn decision_line(decision: &ItemDecision) -> String {
    let mut line = format!(
        "- **{}** — {}",
        one_line(&decision.question),
        one_line(&decision.chosen.label)
    );
    if !decision.chosen.detail.trim().is_empty() {
        line.push_str(&format!(": {}", one_line(&decision.chosen.detail)));
    }
    let recommendation = match decision.recommended.as_deref() {
        Some(id) if id == decision.chosen.id => "the recommended option".to_string(),
        Some(id) => format!("recommended: `{id}`"),
        None => "no recommendation".to_string(),
    };
    line.push_str(&format!(
        " (decided by {}; {recommendation})",
        one_line(&decision.decided_by)
    ));
    line
}

fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}
