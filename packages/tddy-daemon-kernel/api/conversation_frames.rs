//! One live frame of a daemon-run subagent conversation, and the port its readers tail and its
//! recorder publishes into. The broadcast itself is the kernel's `ConversationFrames`.

use tddy_service_interface::proto::acp::AcpAgentMessage;
use tokio::sync::broadcast::Receiver;

/// One frame of a conversation's transcript, and where in it the frame sits.
#[derive(Clone, Debug, PartialEq)]
pub struct ConversationFrame {
    /// The frame's 0-based position in the conversation's transcript.
    pub seq: u64,
    pub frame: AcpAgentMessage,
}

/// Every conversation's frame broadcast, keyed by session id and conversation id.
pub trait ConversationFrameFeed: Send + Sync {
    /// Subscribe to a conversation's frames, creating its channel on first use.
    fn subscribe(&self, session_id: &str, conversation_id: &str) -> Receiver<ConversationFrame>;

    /// Publish a frame of a conversation to its subscribers. A no-op when none is subscribed.
    fn publish(&self, session_id: &str, conversation_id: &str, frame: ConversationFrame);
}
