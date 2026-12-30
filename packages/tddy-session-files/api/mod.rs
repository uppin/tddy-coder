//! What a caller of the session files needs without its handling: the context-doc and attachment
//! values, and the ports a session list, a session launch, a context sync, a host document read and
//! a session's own files go through.
//!
//! The handling itself — manifest resolution, disk stats, the attachment scan and copy — stays in
//! `tddy-session-files`; this interface holds only the values and the ports.

pub mod attachment_progress;
pub mod attachment_prompt;
pub mod context_docs;
pub mod context_sync;
pub mod host_documents;
pub mod launch_session_files;
pub mod session_files;
