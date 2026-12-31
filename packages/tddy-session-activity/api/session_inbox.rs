//! What a session reads of the messages other sessions sent it (`#activity-wake` 5/5). Reading
//! through the inbox position stays in the implementation's `session_messages`.

use crate::api::project_notifications::ProjectNotificationRecord;

/// One message, as a read hands it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InboxMessage {
    /// The message's record in the project log.
    pub seq: u64,
    pub message_id: String,
    /// The sender.
    pub from_session_id: String,
    /// The host the sender runs on, for a message another host relayed here (n5); `None` for a
    /// sender on this host.
    pub from_daemon_instance_id: Option<String>,
    /// The sender's display label.
    pub from: String,
    /// The message this one replies to.
    pub reply_to: Option<String>,
    pub text: String,
    pub sent_at_unix_ms: u64,
}

impl InboxMessage {
    /// The message `record` carries, or `None` for a record that is not a message.
    pub fn of(record: &ProjectNotificationRecord) -> Option<Self> {
        let message = record.message.as_ref()?;
        Some(Self {
            seq: record.seq,
            message_id: message.message_id.clone(),
            from_session_id: record.session_id.clone(),
            from_daemon_instance_id: record.daemon_instance_id.clone(),
            from: record.label.clone(),
            reply_to: message.reply_to.clone(),
            text: message.text.clone(),
            sent_at_unix_ms: record.at_unix_ms,
        })
    }
}

/// What one `ReadSessionMessages` hands its reader, read as it is answered.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct InboxRead {
    /// The unread messages addressed to the reader, oldest first, each once; at most the
    /// implementation's page of messages.
    pub messages: Vec<InboxMessage>,
    /// Messages addressed to the reader that the log evicted before they could be read.
    pub lost: u64,
    /// Whether more unread messages wait after these.
    pub has_more: bool,
}
