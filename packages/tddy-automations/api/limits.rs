//! The bounds an automation is held to.

/// The most automations one project keeps on one host.
pub const MAX_AUTOMATIONS_PER_PROJECT: usize = 32;
/// The shortest interval trigger: a minute.
pub const MIN_INTERVAL_SECS: u64 = 60;
/// The longest interval trigger: a week.
pub const MAX_INTERVAL_SECS: u64 = 604_800;
/// The longest text a delivery action carries, in bytes.
pub const MAX_TEXT_BYTES: usize = 8_192;
/// The longest delay of an event trigger: a day.
pub const MAX_EVENT_DELAY_SECS: u64 = 86_400;
/// The watch kinds an event trigger may ask for: every kind a session watch offers except the four
/// high-volume or owner-only ones (`activity`, `trunk_commit`, `work_queue`, `github_pr`).
/// `tddy_session_activity`'s `WatchKind` names; a test in `tddy-tool-engine` holds this list and
/// [`EXCLUDED_EVENT_KINDS`] to the tools' `WATCH_KINDS`.
pub const EVENT_KINDS: [&str; 12] = [
    "question",
    "permission",
    "turn_finished",
    "waiting_for_input",
    "agent_notification",
    "ended",
    "message",
    "codebase_connection",
    "host",
    "became_idle",
    "became_active",
    "hook_relay",
];
/// The watch kinds an event trigger refuses: high-volume or owner-only.
pub const EXCLUDED_EVENT_KINDS: [&str; 4] = ["activity", "trunk_commit", "work_queue", "github_pr"];
