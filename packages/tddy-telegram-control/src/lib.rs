#![allow(unexpected_cfgs)]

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
//! It sits between [`tddy_telegram`] (the transport, and the chat-side state) and
//! [`tddy_session_lifecycle`] (the sessions it controls), because it needs both and each of them
//! would close a cycle by holding it. No session crate names this crate or `tddy-telegram`: they
//! reach Telegram only through `tddy_daemon_kernel::operator_channel::OperatorChannel`, which
//! `tddy-daemon`'s `runtime` installs.
//!
//! [`TelegramDaemonHooks`]: telegram_session_subscriber::TelegramDaemonHooks

// The interface: under Bazel the `tddy_telegram_control_api` crate, under Cargo the `api/`
// directory beside this file. The implementation depends on its interface and re-exports it, so
// `tddy_telegram_control::api::*` is the same type for every caller; the module re-exports stay
// for existing callers. The `cfg` names the Bazel build (`.bazelrc` sets it for every Rust
// target; Cargo never does).
#[cfg(not(tddy_bazel_api))]
#[path = "../api/mod.rs"]
pub mod api;
#[cfg(tddy_bazel_api)]
pub use tddy_telegram_control_api::api;

pub mod agent_notification_telegram;
pub mod question_alert;
pub mod telegram_bot;
pub mod telegram_multi_select_shortcuts;
pub mod telegram_notifier;
pub mod telegram_session_control;
pub mod telegram_session_subscriber;
