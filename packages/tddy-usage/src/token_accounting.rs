//! Per-conversation token accounting for a session: the token totals a backend reports and the
//! end-of-session summary `tddy-sandbox-app` prints over [`crate::ConversationRecord`]s.
//!
//! Where an agent's usage comes from is its spec's `usage:` binding, evaluated by
//! [`crate::account_on`]; nothing here knows one agent from another.
//!
//! Feature: docs/ft/coder/session-token-accounting.md

use serde::{Deserialize, Serialize};

use crate::ConversationRecord;

/// Token usage — input and output counts, the only two figures every backend reports uniformly.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct TokenUsage {
    pub input_tokens: u64,
    pub output_tokens: u64,
}

impl TokenUsage {
    /// Total tokens — input plus output.
    pub fn total(&self) -> u64 {
        self.input_tokens + self.output_tokens
    }
}

impl std::ops::Add for TokenUsage {
    type Output = TokenUsage;

    fn add(self, other: TokenUsage) -> TokenUsage {
        TokenUsage {
            input_tokens: self.input_tokens + other.input_tokens,
            output_tokens: self.output_tokens + other.output_tokens,
        }
    }
}

/// Render the per-conversation token breakdown a session prints when it ends: one line per
/// conversation followed by a TOTAL row summing the columns.
pub fn format_token_summary(session_id: &str, records: &[ConversationRecord]) -> String {
    let mut lines = vec![format!("Session token usage (session {session_id}):")];

    let mut totals = [0u64; 6];
    for r in records {
        let row = [
            r.input_tokens,
            r.cache_read_tokens,
            r.cache_write_tokens,
            r.output_tokens,
            r.reasoning_tokens,
            r.total_tokens,
        ];
        for (sum, value) in totals.iter_mut().zip(row) {
            *sum += value;
        }
        lines.push(format!(
            "- {} [{}] [{}]: in={} cache_read={} cache_write={} out={} reasoning={} total={} turns={}",
            r.agent,
            r.id,
            r.model,
            row[0],
            row[1],
            row[2],
            row[3],
            row[4],
            row[5],
            r.turns
        ));
    }

    let [input, cache_read, cache_write, output, reasoning, total] = totals;
    lines.push(format!(
        "TOTAL: in={input} cache_read={cache_read} cache_write={cache_write} out={output} reasoning={reasoning} total={total}"
    ));
    lines.join("\n")
}
