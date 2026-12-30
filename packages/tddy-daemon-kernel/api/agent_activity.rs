//! The port of a session's live agent activity: what publishes into it, what tails it, and how a
//! tool call two sources report is paired. The feed itself is the kernel's `AgentActivityHub`.

use tddy_changeset_api::api::agent_activity::AgentActivityRecord;
use tddy_service_interface::proto::acp::AcpAgentMessage;
use tokio::sync::broadcast::Receiver;

/// One tool call as the source that reported it first recorded it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SeenToolCall {
    pub tool_name: String,
    /// The id its rows carry.
    pub call_id: String,
    /// When that source recorded it starting.
    pub started_unix_ms: u64,
}

/// Which source reported a call.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToolCallSource {
    Hooks,
    Transcript,
}

/// Where a session's activity records are published: all a publisher needs of the feed.
pub trait AgentActivitySink: Send + Sync {
    /// Publish a record to a session's subscribers. A no-op when nobody has subscribed.
    fn publish(&self, session_id: &str, record: AgentActivityRecord);
}

/// A session's live activity, as the handlers that stream and record it hold it.
pub trait AgentActivity: AgentActivitySink {
    /// Subscribe to a session's activity records.
    fn subscribe(&self, session_id: &str) -> Receiver<AgentActivityRecord>;

    /// Subscribe to the transcript frames published for a session (a prompt or a reply).
    fn subscribe_frames(&self, session_id: &str) -> Receiver<AcpAgentMessage>;

    /// Publish a transcript frame to a session's frame subscribers.
    fn publish_frame(&self, session_id: &str, frame: AcpAgentMessage);

    /// Record a `call_id` as in flight, awaiting its terminal row.
    fn push_pending(&self, session_id: &str, call_id: &str);

    /// Take the most recent in-flight `call_id` for a session, if any.
    fn pop_pending(&self, session_id: &str) -> Option<String>;

    /// Whether `message` is new for the session among the recent ones; remembered either way.
    fn first_time_spoken(&self, session_id: &str, message: &str) -> bool;

    /// The current turn's tool calls, as each source reported them.
    fn tool_turns(&self) -> &dyn ToolTurnPairs;
}

/// The tool calls of a session's current turn, paired across its hooks and its transcript.
pub trait ToolTurnPairs: Send + Sync {
    /// `source` reported `call`: the call the other source reported first for the same tool this
    /// turn, when there is one; otherwise `call` is remembered for the other source to pair with.
    fn saw(
        &self,
        session_id: &str,
        source: ToolCallSource,
        call: SeenToolCall,
    ) -> Option<SeenToolCall>;

    /// The transcript call id a hook-reported `call_id` was paired with.
    fn adopted_id(&self, session_id: &str, call_id: &str) -> Option<String>;

    /// When the earliest hook-reported call the transcript has not reached yet started.
    fn earliest_unreached_hook_call(&self, session_id: &str) -> Option<u64>;

    /// The hooks reported the session's turn ending at `at_unix_ms`.
    fn hooks_turn_ended(&self, session_id: &str, at_unix_ms: u64);

    /// The transcript reached the session's turn's end.
    fn transcript_turn_ended(&self, session_id: &str);
}
