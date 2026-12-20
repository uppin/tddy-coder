//! `Debug` for the operator prompt answer, which `build.rs` generates without prost's derive: a
//! derived `Debug` prints every field, so any `{:?}` of one — a log line, a panic message, a failing
//! assertion — would print the plaintext answer (`#vault-prompt` 2/5). The session token beside it
//! is a bearer credential, and is redacted with it.

use std::fmt;

use crate::proto::operator_prompts::AnswerOperatorPromptRequest;

const REDACTED: &str = "[redacted]";

impl fmt::Debug for AnswerOperatorPromptRequest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AnswerOperatorPromptRequest")
            .field("session_token", &REDACTED)
            .field("daemon_instance_id", &self.daemon_instance_id)
            .field("prompt_id", &self.prompt_id)
            .field("answer", &REDACTED)
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_answer_and_the_token_never_reach_a_debug_line() {
        // Given an answer carrying a passphrase
        let request = AnswerOperatorPromptRequest {
            session_token: "the-operators-token".to_string(),
            daemon_instance_id: "daemon-a".to_string(),
            prompt_id: "prompt-1".to_string(),
            answer: b"correct horse battery staple".to_vec(),
        };

        // When it is formatted for a log
        let line = format!("{request:?}");

        // Then neither secret appears, and what identifies the prompt does
        assert!(!line.contains("correct horse"), "{line}");
        assert!(!line.contains("the-operators-token"), "{line}");
        assert!(line.contains("prompt-1"), "{line}");
    }
}
