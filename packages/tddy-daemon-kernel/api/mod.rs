//! The kernel's interface: the values, resolver aliases and port traits a daemon subsystem holds
//! without depending on the kernel's implementation.
//!
//! A caller that needs only what is here depends on this crate (`tddy-daemon-kernel/api`), never
//! on the kernel — the deep module keeps everything that reads the process environment, serves a
//! socket, or maps a config value onto a consuming crate's type. The peer-forwarding surface is
//! here too — the [`CommonRoom`] a daemon forwards over, the [`PeerCalls`] port, the routing
//! vocabulary and the daemon's two ids — because the subsystems that route live outside the
//! kernel and the transport underneath the room is the [`tddy_daemon_extensions`] `PeerForwarder`
//! contract. The kernel re-exports every name here, so a caller that already depends on the
//! kernel changes no path.

pub mod agent_activity;
pub mod agent_list_mapping;
pub mod agent_notification_limits;
mod agent_tool_sockets;
pub mod conversation_frames;
pub mod daemon_identity;
pub mod live_sessions;
pub mod notification_markdown;
pub mod operator_channel;
pub mod peer_calls;
mod peer_calls_port;
pub mod peer_forwarding;
mod rpc_activity;
pub mod session_notification;
pub mod stream_relay;
pub mod user_dirs;

pub use agent_notification_limits::{validate_agent_notification, MAX_BODY_CHARS, MAX_TITLE_CHARS};
pub use agent_tool_sockets::{AgentToolSocketBinder, UserScopedService};
pub use daemon_identity::DaemonIdentity;
pub use live_sessions::{HeldSessions, LiveSessions, NoHeldSessions};
pub use notification_markdown::{escape_html, to_plain_text, to_telegram_html};
pub use peer_calls::{ForwardedStartFailure, PeerCalls};
pub use peer_forwarding::{
    classify_peer_route, daemon_rpc_identity, session_room_name, CommonRoom, PeerRoute,
    PEER_FORWARD_STREAM_IDLE_TIMEOUT, PEER_FORWARD_TIMEOUT,
};
pub use rpc_activity::RpcActivity;
pub use user_dirs::UserDirs;

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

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

/// Milliseconds since the Unix epoch, saturating rather than wrapping.
///
/// **This function resolves a real inconsistency rather than relocating one.** Of the three
/// implementations it replaces, one saturated at `u64::MAX`, one returned `i64` with an explicit
/// pre-1970 refusal, and one used a bare `as u64` cast that **truncates**. A truncating cast is the
/// wrong behaviour for a timestamp: it turns a clock far in the future into a timestamp in the past,
/// silently, which is indistinguishable from correct data downstream.
///
/// Saturation is chosen over the `i64` refusal because every caller here stamps a record it is
/// about to write, and a caller that cannot proceed without a plausible clock is better served by
/// checking the clock than by receiving an error from a timestamp function. Callers that need the
/// pre-1970 diagnostic keep their own check.
#[must_use]
pub fn now_unix_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(unix_ms_of)
        .unwrap_or_default()
}

/// The conversion [`now_unix_ms`] is built on: milliseconds since the epoch, saturated at
/// `u64::MAX`.
///
/// Split out from the clock read because it is the half that carries the behaviour decision, and a
/// function that reads `SystemTime::now()` cannot be handed a duration that overflows — a test
/// against the wall clock would pass just as happily against the truncating cast this replaces.
/// `Duration` counts seconds in a `u64`, so its millisecond count genuinely does not fit in one.
fn unix_ms_of(since_epoch: std::time::Duration) -> u64 {
    u64::try_from(since_epoch.as_millis()).unwrap_or(u64::MAX)
}

#[cfg(test)]
mod clock_tests {
    use super::*;
    use std::time::Duration;

    /// That the epoch and the unit are right: a stamp taken now has to land in this century. This
    /// says nothing about overflow — see [`saturates_a_millisecond_count_too_large_for_a_u64`],
    /// which is where that decision is actually pinned.
    #[test]
    fn stamps_a_plausible_current_time() {
        // Given a clock that is roughly now
        // When
        let stamped = now_unix_ms();

        // Then — after 2020-01-01 and before 2100-01-01, which is as tight as a wall clock allows
        assert!(
            stamped > 1_577_836_800_000,
            "stamp {stamped} is before 2020"
        );
        assert!(stamped < 4_102_444_800_000, "stamp {stamped} is after 2100");
    }

    /// A smoke test on the clock read, and nothing more: two reads nanoseconds apart would come
    /// back ordered from a truncating implementation too. The overflow behaviour is the
    /// conversion's, and it is asserted on the conversion.
    #[test]
    fn stamps_do_not_go_backwards() {
        // Given
        let first = now_unix_ms();

        // When
        let second = now_unix_ms();

        // Then
        assert!(second >= first, "{second} came back before {first}");
    }

    /// The behaviour decision this crate records. Of the three implementations consolidated here
    /// one used a bare `as u64`, which **wraps**: a clock far in the future comes back as a
    /// timestamp in the past, and downstream that is indistinguishable from correct data. The
    /// ceiling has to be reached and stayed at.
    #[test]
    fn saturates_a_millisecond_count_too_large_for_a_u64() {
        // Given a duration whose millisecond count overflows `u64` — `Duration` counts seconds in
        // a `u64`, so this is representable as a duration and not as a stamp
        let far_future = Duration::from_secs(u64::MAX);

        // When
        let stamped = unix_ms_of(far_future);

        // Then — the ceiling, not the wrapped remainder a truncating cast would produce
        assert_eq!(
            stamped,
            u64::MAX,
            "{} ms saturates to the ceiling; a truncating cast would have wrapped it to {}",
            far_future.as_millis(),
            far_future.as_millis() as u64
        );
    }

    /// Saturation must not start early: the largest stamp a `u64` can hold is a real timestamp, not
    /// an overflow, and it comes back exactly.
    #[test]
    fn converts_the_largest_representable_millisecond_count_exactly() {
        // Given
        let at_the_ceiling = Duration::from_millis(u64::MAX);

        // When
        let stamped = unix_ms_of(at_the_ceiling);

        // Then
        assert_eq!(stamped, u64::MAX);
    }

    /// The ordinary case the clock actually hands it, so the ceiling logic cannot be hiding a
    /// constant.
    #[test]
    fn converts_a_duration_the_clock_plausibly_yields_to_its_milliseconds() {
        // Given 2020-01-01T00:00:00Z as the clock would report it
        let since_epoch = Duration::from_secs(1_577_836_800) + Duration::from_millis(250);

        // When
        let stamped = unix_ms_of(since_epoch);

        // Then
        assert_eq!(stamped, 1_577_836_800_250);
    }
}
