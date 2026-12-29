//! What a caller of the session activity needs without its handling: the payload-to-request
//! mapping and decision encoding an agent's lifecycle hook goes through, the host's process-table
//! probes a shutdown signals through, and the two ports a leaf crate needs to publish a session's
//! notifications and name it the way every other surface does.
//!
//! The handling itself — the reports' RPC serving, the notification bus's subscribers, the label
//! rule's list enrichment — stays in the implementation; `tddy-session-activity` re-exports this
//! interface at `tddy_session_activity::api`.

pub mod codebase_host_reports;
pub mod hook_decision;
pub mod hook_request;
pub mod notification_publisher;
pub mod process_probe;
pub mod session_deltas;
pub mod session_labels;
