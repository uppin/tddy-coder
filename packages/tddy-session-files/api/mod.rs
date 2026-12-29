//! What a caller of the session files needs without its handling: the context-doc values
//! and the port that lists them.
//!
//! The listing itself — manifest resolution, disk stats, the attachment scan — stays in
//! `tddy-session-files`; this interface holds only the values and the port.

pub mod context_docs;
