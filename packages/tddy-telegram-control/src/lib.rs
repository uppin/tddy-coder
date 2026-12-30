//! The Telegram control plane: everything that turns a chat into a session front-end on top of the
//! daemon's session lifecycle.
//!
//! - [`question_alert`] — the message that tells the operator what a session is asking.
//! - [`telegram_bot`] — the long-polling dispatcher, routing inbound messages and callbacks.
//! - [`telegram_session_control`] — the harness those updates drive: pickers, session start,
//!   elicitation answers, chaining, the session list.
//! - [`telegram_notifier`] — the session watcher that turns presenter events into chat messages.
//! - [`telegram_multi_select_shortcuts`] — the *choose none* / *choose recommended* callbacks.
//! - [`telegram_session_subscriber`] — [`TelegramDaemonHooks`], the daemon's shared Telegram
//!   handles, and the operator channel the session host and the notification bus are wired with.
//!
//! It holds the chat-side state ([`active_elicitation`], [`telegram_tracked_session`],
//! [`elicitation`], [`telegram_github_link`]) and sits between `tddy-telegram` (the transport) and
//! the sessions it controls, which it reaches only through the ports in its own interface
//! ([`api`]: the session catalog, the presenter ports, the project registry and the session
//! identity), because it needs both and each of them would close a cycle by holding it. No
//! session crate names this crate or `tddy-telegram`: they reach Telegram only through
//! `tddy_daemon_kernel_api::api::operator_channel::OperatorChannel`, which `tddy-daemon`'s `runtime`
//! installs.
//!
//! [`TelegramDaemonHooks`]: telegram_session_subscriber::TelegramDaemonHooks

// The interface: the `tddy_telegram_control_api` crate, built from the `api/` directory beside
// this file. The implementation depends on it and re-exports it, so the module re-exports stay
// for existing callers.
pub use tddy_telegram_control_api::api;

pub mod active_elicitation;
pub mod agent_notification_telegram;
pub mod elicitation;
pub mod question_alert;
pub mod telegram_bot;
pub mod telegram_github_link;
pub mod telegram_multi_select_shortcuts;
pub mod telegram_notifier;
pub mod telegram_session_control;
pub mod telegram_session_subscriber;
pub mod telegram_tracked_session;

/// The recording sender the unit tests share with the integration suites.
#[cfg(test)]
#[path = "../tests/support/in_memory_sender.rs"]
mod in_memory_sender;
