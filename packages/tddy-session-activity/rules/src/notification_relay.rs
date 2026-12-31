//! The wire form of the notification relay between two hosts: what one host hands another and what
//! comes back.
//!
//! It rides `ExecuteTool` under two internal names ([`RELAY_SESSION_NOTIFICATIONS`],
//! [`FOLLOW_SESSION_NOTIFICATIONS`]) that no tool listing offers and that a daemon serves only to a
//! peer over the common room.
//!
//! Feature: docs/ft/daemon/project-concept.md#watching-sessions-on-other-hosts

use serde::{Deserialize, Serialize};

/// The internal `ExecuteTool` name a relay batch rides under. Never a tool: no listing offers it,
/// and a daemon serves it only to a peer over the common room.
pub const RELAY_SESSION_NOTIFICATIONS: &str = "tddy.relay.SessionNotifications";
/// The internal `ExecuteTool` name a follow registration rides under; as
/// [`RELAY_SESSION_NOTIFICATIONS`].
pub const FOLLOW_SESSION_NOTIFICATIONS: &str = "tddy.relay.FollowSession";

/// Whether `tool_name` is one of the relay's internal names.
pub fn is_relay_tool(tool_name: &str) -> bool {
    tool_name == RELAY_SESSION_NOTIFICATIONS || tool_name == FOLLOW_SESSION_NOTIFICATIONS
}

/// One relayed record: the record as its own host persists it, and the session held on the
/// receiving host it is relayed for.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RelayedRecord {
    /// The record in the log's own JSON form (the session activity's `record_json`).
    pub record_json: String,
    /// The orchestrator that started the record's session, the recipient of its message, or the
    /// owner of the watch that follows it.
    pub anchor_session_id: String,
}

/// A batch of one project's records, for one user, relayed to one host.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RelayRequest {
    /// The sending host: where the records' sessions run.
    pub origin_daemon_instance_id: String,
    pub project_id: String,
    /// The GitHub login the records' OS user maps to on the sender; the receiver maps it to its own.
    pub github_user: String,
    /// Oldest first, each with its `seq` on the origin.
    pub records: Vec<RelayedRecord>,
    /// How many of the origin's records for this receiver were evicted before they were relayed.
    pub lost: u64,
    /// The highest origin `seq` the batch covers.
    pub through_seq: u64,
}

/// A receiver's acknowledgement of a [`RelayRequest`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct RelayAck {
    /// The highest origin `seq` the receiver holds of the batch's origin and project.
    pub received_through_seq: u64,
}

/// A watch on another host follows one of this host's sessions by name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FollowRequest {
    /// The host whose watch follows the session.
    pub follower_daemon_instance_id: String,
    pub project_id: String,
    pub session_id: String,
    /// The follower's session that holds the watch.
    pub watcher_session_id: String,
    pub until_unix_ms: u64,
    pub github_user: String,
    /// Whether the watch that follows asks for the `activity` kind on the session: the follower
    /// publishes — and so records — the session's tool calls' ends only while something asks.
    ///
    /// Not `deny_unknown_fields` — the only struct here that isn't — so a follower built before
    /// the field existed still registers a follow that names it: its watches get every record
    /// they always got, and the activity records it never asked for are simply never published.
    #[serde(default)]
    pub wants_activity: bool,
}
