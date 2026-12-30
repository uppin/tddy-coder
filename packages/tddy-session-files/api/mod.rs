//! What a caller of the session files needs without its handling: the context-doc and attachment
//! values, and the ports a session list and a session launch read them through.
//!
//! The handling itself — manifest resolution, disk stats, the attachment scan and copy — stays in
//! `tddy-session-files`; this interface holds only the values and the ports.

pub mod attachment_progress;
pub mod attachment_prompt;
pub mod context_docs;
pub mod launch_session_files;
