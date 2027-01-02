//! The wire form of item state sent to the daemon that holds a queue (`#queue-truth` 4/12): the
//! internal `ExecuteTool` name it rides under, the typed call and its answer, and the one codec both
//! ends use.
//!
//! It is a direct call to the queue's host, served only to a peer daemon over the common room and
//! answered once the host has applied it — not the notification relay, whose log-and-cursor design
//! has paths that drop a record without telling anyone.

use serde::{Deserialize, Serialize};

use crate::changeset::BadgeTone;

/// The internal `ExecuteTool` name an item-state call rides under. Never a tool: no listing offers
/// it, and a daemon serves it only to a peer over the common room.
pub const APPLY_ITEM_SIGNALS: &str = "tddy.queue.ApplyItemSignals";

/// Whether `tool_name` is the item-state call's internal name.
pub fn is_queue_sync_tool(tool_name: &str) -> bool {
    tool_name == APPLY_ITEM_SIGNALS
}

/// What names an item by the session that works it, instead of by its id in the queue.
///
/// A session started from another host's orchestrator records that orchestrator and its host, not
/// the node it works — the node is linked to the session in the queue's own record, on the queue's
/// host. So a write for such a session names the item `session:<session id>`, and the queue's host
/// finds the node whose `session_id` that is.
pub const SESSION_ITEM_PREFIX: &str = "session:";

/// The item id that names "the item `session_id` works".
pub fn item_id_of_session(session_id: &str) -> String {
    format!("{SESSION_ITEM_PREFIX}{session_id}")
}

/// The session `item_id` names, when it names an item by its session.
pub fn session_of_item_id(item_id: &str) -> Option<&str> {
    item_id.strip_prefix(SESSION_ITEM_PREFIX)
}

/// One batch of signal writes for an item, as it crosses to the queue's host.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ItemSignalsCall {
    /// The GitHub user the queue belongs to; the call carries a relay token minted for them.
    pub github_user: String,
    /// The queue, named by its owner session.
    pub queue_owner_session_id: String,
    /// The item in it: its id, or [`item_id_of_session`].
    pub item_id: String,
    pub source: String,
    /// The sending daemon, and the sequence it sent this batch under; the host applies each once.
    pub origin_daemon_instance_id: String,
    pub sequence: u64,
    pub writes: Vec<SignalWriteCall>,
}

/// One signal write of a call.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SignalWriteCall {
    pub key: String,
    /// What the signal becomes; absent clears it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<SignalValueCall>,
}

/// A signal's text and tone.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SignalValueCall {
    pub text: String,
    pub tone: BadgeTone,
}

/// The queue host's answer to an applied call: how many changes it wrote (none when the item
/// already stood so, or the batch was applied before).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ItemSignalsAck {
    pub applied: usize,
}

/// The call as it rides in `args_json`.
pub fn encode_call(call: &ItemSignalsCall) -> Result<String, String> {
    serde_json::to_string(call).map_err(|error| format!("encode the item-state call: {error}"))
}

/// The call an `args_json` holds.
pub fn decode_call(text: &str) -> Result<ItemSignalsCall, String> {
    serde_json::from_str(text).map_err(|error| format!("not an item-state call: {error}"))
}

/// The answer as it rides in `result_json`.
pub fn encode_ack(ack: &ItemSignalsAck) -> Result<String, String> {
    serde_json::to_string(ack).map_err(|error| format!("encode the item-state answer: {error}"))
}

/// The answer a `result_json` holds.
pub fn decode_ack(text: &str) -> Result<ItemSignalsAck, String> {
    serde_json::from_str(text).map_err(|error| format!("not an item-state answer: {error}"))
}
