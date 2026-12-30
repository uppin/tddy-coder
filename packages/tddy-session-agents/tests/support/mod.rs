//! Doubles of the two live feeds, for suites that assert the transcript on disk and the RPC answers
//! and read neither feed.

use tddy_changeset_api::api::agent_activity::AgentActivityRecord;
use tddy_daemon_kernel_api::api::agent_activity::AgentActivitySink;
use tddy_daemon_kernel_api::api::conversation_frames::{ConversationFrame, ConversationFrameFeed};
use tokio::sync::broadcast;

/// A conversation-frame feed that drops what is published: a subscriber's channel is closed.
pub struct DroppedFrames;

impl ConversationFrameFeed for DroppedFrames {
    fn subscribe(&self, _: &str, _: &str) -> broadcast::Receiver<ConversationFrame> {
        broadcast::channel(1).1
    }

    fn publish(&self, _: &str, _: &str, _: ConversationFrame) {}
}

/// An activity sink that drops the records it is given.
pub struct DroppedActivity;

impl AgentActivitySink for DroppedActivity {
    fn publish(&self, _: &str, _: AgentActivityRecord) {}
}
