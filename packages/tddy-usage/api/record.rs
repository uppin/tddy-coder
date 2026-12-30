//! The canonical, agent-neutral record of one conversation's usage.

use serde::{Deserialize, Serialize};

/// One conversation's accounting: the main agent or a subagent. This is the wire shape shared by
/// the `subagent_list` MCP tool, the accounting file the in-jail MCP server writes, and the
/// summary renderer — hence the camelCase token fields.
///
/// The counters are disjoint: `input_tokens` is fresh input only (no cache), and `output_tokens`
/// excludes reasoning, so `total_tokens` is their plain sum. Every field after `turns` is defaulted
/// on read, so an accounting file an older writer produced still reads.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ConversationRecord {
    pub agent: String,
    pub id: String,
    pub model: String,
    #[serde(rename = "inputTokens")]
    pub input_tokens: u64,
    #[serde(rename = "outputTokens")]
    pub output_tokens: u64,
    #[serde(rename = "totalTokens")]
    pub total_tokens: u64,
    pub turns: u32,
    #[serde(rename = "cacheReadTokens", default)]
    pub cache_read_tokens: u64,
    #[serde(rename = "cacheWriteTokens", default)]
    pub cache_write_tokens: u64,
    #[serde(rename = "reasoningTokens", default)]
    pub reasoning_tokens: u64,
    /// The cost the source reported, in US dollars. `None` when it reported none.
    #[serde(rename = "costUsd", default, skip_serializing_if = "Option::is_none")]
    pub cost_usd: Option<f64>,
    /// The conversation this one is nested under. `None` for a top-level conversation.
    #[serde(rename = "parentId", default, skip_serializing_if = "Option::is_none")]
    pub parent_id: Option<String>,
}

impl ConversationRecord {
    /// A top-level conversation whose source reports only fresh input and output: no cache,
    /// reasoning or cost, and no parent.
    pub fn new(
        agent: impl Into<String>,
        id: impl Into<String>,
        model: impl Into<String>,
        input_tokens: u64,
        output_tokens: u64,
        turns: u32,
    ) -> Self {
        Self {
            agent: agent.into(),
            id: id.into(),
            model: model.into(),
            input_tokens,
            output_tokens,
            total_tokens: input_tokens + output_tokens,
            turns,
            cache_read_tokens: 0,
            cache_write_tokens: 0,
            reasoning_tokens: 0,
            cost_usd: None,
            parent_id: None,
        }
    }
}
