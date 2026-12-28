//! What an agent is doing, what a session's status is, and the transcript of both.
//!
//! Extracted from `tddy-daemon` by `#unbundle` node 7, serving `activity.ActivityService` —
//! families M and N, 8 methods. It publishes into and reads from
//! [`tddy_daemon_kernel::AgentActivityHub`], which is node 1's.
//!
//! # The delta tick numbering changed with this move, deliberately
//!
//! `docs/dev/changesets/2026-09-09-unbundle-session-agent-services.md` records the fix, closing the
//! `docs/dev/todo/` entry that raised it: a session's first activity delta used to be numbered 0 — which is also the wire's "no tick"
//! value, so a consumer could not tell *the first delta* from *no delta yet*.
//!
//! `StreamAgentActivityDelta` moved to a **new proto** in this node, and carrying that ambiguity
//! into a fresh schema would have made it permanent. So [`FIRST_TICK`] is 1 and [`NO_TICK`] is 0.
//!
//! The rule itself lives in `tddy-service` beside `activity.proto` — see
//! [`tddy_service::session_activity::next_tick`] for why — and is re-exported here because this is
//! the crate that stamps the ticks.

// The interface: the `tddy_session_activity_api` crate, built from the `api/` directory beside this
// file. The implementation depends on it and re-exports it.
pub use tddy_session_activity_api::api;

pub mod answer_wait;
pub mod answers;
pub mod antigravity_guard;
pub mod codebase_connection;
mod codebase_connection_activity;
pub mod freeze_watchdog;
pub mod hook_decision;
pub mod hook_request;
pub mod idle_transitions;
pub mod lsp_roots;
pub mod notification_relay;
pub mod orchestrator_presence;
pub mod path_access;
pub mod path_grants;
pub mod pending_answers;
pub mod pending_elicitation;
pub mod pending_question_notice;
mod pending_question_record;
pub mod pr_activity;
pub mod presenter_intent_client;
pub mod presenter_observer_spawn;
pub mod presenter_observer_task;
pub mod project_notification_log;
pub mod remote_git_pack_execution;
pub mod service;
pub mod session_deletion;
pub mod session_list_enrichment;
pub mod session_messages;
pub mod session_notification_publishing;
pub mod session_notification_subscribers;
pub mod session_notifications;
pub mod session_reader;
pub mod session_watches;
pub mod streams;
pub mod trunk_watch;
pub mod user_sessions_path;
pub mod work_queue_activity;

pub use crate::api::session_labels::SessionLabels;
pub use crate::service::ports::ActivityPorts;
pub use crate::service::ports::DeltaLookup;
pub use crate::service::ports::DeltaScope;
pub use crate::service::ports::MeasuredDelta;
pub use crate::service::ports::NoSessionDeltaStores;
pub use crate::service::ports::OsUserResolver;
pub use crate::service::ports::SessionDeltaStores;
pub use service::{
    ActivityServiceImpl, AnswerWaitPorts, TranscriptLine, SESSION_NOT_REGISTERED_YET,
};

/// How a session's activity deltas are numbered: the wire's absent value, the first real tick, and
/// the rule that produces the next one.
///
/// Defined in `tddy-service` and re-exported here. The producer of these ticks is this crate and
/// `tddy-daemon-livekit`'s session room; the consumer is `tddy-session-sync`, a standalone shipped
/// binary. Reaching the rule through this crate would put its `livekit` dependency tree in that
/// binary for three symbols.
pub use tddy_service::session_activity::{next_tick, FIRST_TICK, NO_TICK};
