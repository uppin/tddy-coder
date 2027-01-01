//! What a caller of the session activity needs without its handling: the payload-to-request
//! mapping and decision encoding an agent's lifecycle hook goes through, the host's process-table
//! probes a shutdown signals through, and the two ports a leaf crate needs to publish a session's
//! notifications and name it the way every other surface does.
//!
//! The session host's records, its notification subscribers, the transcript line its followers
//! deliver and the watchers it starts are ports and values here too.
//!
//! The handling itself — the reports' RPC serving, the notification bus's subscribers, the label
//! rule's list enrichment — stays in the implementation; `tddy-session-activity` re-exports this
//! interface at `tddy_session_activity::api`.

pub mod codebase_host_reports;
pub mod hook_decision;
pub mod hook_request;
pub mod notification_publisher;
pub mod notification_relay;
pub mod notification_subscriber;
pub mod own_session_ssh_keys;
pub mod path_access;
pub mod presenter_observers;
pub mod process_probe;
pub mod project_notifications;
pub mod pull_request_watch;
pub mod session_answers;
pub mod session_deltas;
pub mod session_inbox;
pub mod session_labels;
pub mod session_records;
pub mod session_waits;
pub mod session_watches;
pub mod transcript_line;
