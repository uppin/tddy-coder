//! One line of a session's agent transcript, as its follower delivers it.

use tddy_coding_agent_specs_api::api::TranscriptEntry;

/// One line of a session's agent transcript, as its follower delivers it.
#[derive(Debug, Clone, PartialEq)]
pub struct TranscriptLine {
    pub session_id: String,
    /// The OS user the session belongs to: whose sessions directory holds it.
    pub os_user: String,
    /// What the line says, mapped by the session's spec, in the line's order.
    pub entries: Vec<TranscriptEntry>,
    /// The byte just past the line in the transcript file: names a tool call the transcript alone
    /// reports, so a re-read line names it the same.
    pub end_offset: u64,
}
