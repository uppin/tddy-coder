//! The kernel's interface: the values, resolver aliases and port traits a daemon subsystem holds
//! without depending on the kernel's implementation.
//!
//! A caller that needs only what is here depends on this crate (`tddy-daemon-kernel/api`), never
//! on the kernel — the deep module keeps everything that reads the process environment, serves a
//! socket, or maps a config value onto a consuming crate's type. The kernel re-exports every name
//! here, so a caller that already depends on the kernel changes no path.

pub mod agent_notification_limits;
mod agent_tool_sockets;
pub mod live_sessions;
pub mod notification_markdown;
mod rpc_activity;
pub mod user_dirs;

pub use agent_notification_limits::{validate_agent_notification, MAX_BODY_CHARS, MAX_TITLE_CHARS};
pub use agent_tool_sockets::UserScopedService;
pub use live_sessions::{HeldSessions, LiveSessions, NoHeldSessions};
pub use notification_markdown::{escape_html, to_plain_text, to_telegram_html};
pub use rpc_activity::RpcActivity;
pub use user_dirs::UserDirs;

use std::path::PathBuf;
use std::sync::Arc;

/// Resolve a session token to the OS user that owns it.
///
/// The daemon builds exactly one of these — `auth::build_auth_entries` returns it — and every
/// service authenticates with a clone. It is an alias rather than a trait because the daemon's
/// wiring layer supplies a closure over the configured user mapping, and a trait would need a type
/// per closure.
pub type SessionUserResolver = Arc<dyn Fn(&str) -> Option<String> + Send + Sync>;

/// Who holds a session token: the login it acts for, and whether it is the operator's own, an
/// agent's or a daemon's relay credential (`#key-unlock` 3/7).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionCaller {
    /// The GitHub login the token acts for. An agent's token acts for its operator's login.
    pub login: String,
    pub principal: CallerPrincipal,
}

/// The kind of credential a session token is, from its verified claims.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CallerPrincipal {
    /// The operator's own sign-in.
    Operator,
    /// Minted for a session's agent, under the operator it acts for.
    Agent,
    /// Minted by a daemon for its own call to a peer.
    Relay,
}

/// Resolve a session token to its [`SessionCaller`], or `None` for a token that does not verify.
/// An alias for the same reason [`SessionUserResolver`] is one.
pub type SessionCallerResolver = Arc<dyn Fn(&str) -> Option<SessionCaller> + Send + Sync>;

/// Resolve a session token to the base directory that user's sessions live under.
pub type SessionsBaseResolver = Arc<dyn Fn(&str) -> Option<PathBuf> + Send + Sync>;

/// Frame size for streamed host documents.
///
/// A `ReadHostDocument` response and a `StreamReadHostDocument` chunk are framed identically, so a
/// consumer that switches between them sees the same boundaries.
pub const HOST_DOCUMENT_FRAME_BYTES: usize = 48 * 1024;

/// A trimmed string, or `None` when it was blank.
///
/// Duplicated inside `connection_service` and recorded in `docs/dev/todo/`. Every subsystem that
/// carries handlers out of that file needs it, so it lands here once instead of once per crate.
#[must_use]
pub fn trim_to_option(value: &str) -> Option<String> {
    let trimmed = value.trim();
    match trimmed.is_empty() {
        true => None,
        false => Some(trimmed.to_string()),
    }
}
