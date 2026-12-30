//! NDJSON stream parsing for agent CLIs (Claude, Cursor) --output-format=stream-json.

pub mod claude;
pub mod codex;
pub mod cursor;
pub mod progress;

pub use claude::process_ndjson_stream;
pub use progress::ProgressEvent;

use serde::Deserialize;
use tddy_workflow::questions::{ClarificationQuestion, QuestionOption};

pub use tddy_agent_backend_api::api::adapters::StreamResult;

#[derive(Debug, Deserialize)]
struct AskUserQuestionInput {
    #[serde(default)]
    questions: Vec<AskQuestionItem>,
}

fn default_allow_other() -> bool {
    true
}

#[derive(Debug, Deserialize)]
struct AskQuestionItem {
    #[serde(default)]
    question: String,
    #[serde(default)]
    header: String,
    #[serde(default)]
    options: Vec<AskOptionItem>,
    #[serde(default, rename = "multiSelect")]
    multi_select: bool,
    #[serde(default = "default_allow_other", rename = "allowOther")]
    allow_other: bool,
}

#[derive(Debug, Deserialize)]
struct AskOptionItem {
    #[serde(default)]
    label: String,
    #[serde(default)]
    description: String,
}

pub(crate) fn parse_ask_user_question(input: &serde_json::Value) -> Vec<ClarificationQuestion> {
    let parsed: AskUserQuestionInput = match serde_json::from_value(input.clone()) {
        Ok(p) => p,
        Err(_) => return vec![],
    };
    parsed
        .questions
        .into_iter()
        .map(|q| ClarificationQuestion {
            header: q.header,
            question: q.question,
            options: q
                .options
                .into_iter()
                .map(|o| QuestionOption {
                    label: o.label,
                    description: o.description,
                })
                .collect(),
            multi_select: q.multi_select,
            allow_other: q.allow_other,
        })
        .collect()
}
