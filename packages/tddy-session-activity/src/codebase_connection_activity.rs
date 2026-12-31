use crate::codebase_connection::CodebaseHostTransition;
use crate::codebase_connection::DisconnectReason;
use tddy_daemon_kernel_api::api::session_notification::{
    SessionNotification, SessionNotificationKind, SessionNotificationSource,
};
use tddy_session_activity_rules::codebase_connection::CodebaseHostSubscription;

/// How long a host must stay away before `disconnected` is announced. A host that comes back
/// inside it announces nothing at all — no flap reaches anyone.
pub const DEFAULT_DISCONNECT_DEBOUNCE_MS: u64 = 15_000;

/// The one line a transition reads as:
/// - `codebase host mac-studio connected`
/// - `codebase host mac-studio connected again after 2m 05s`
/// - `codebase host mac-studio disconnected: left the common room`
/// - `codebase host udoo disconnected: did not answer: <failure>`
pub fn codebase_connection_text(transition: &CodebaseHostTransition) -> String {
    match transition {
        CodebaseHostTransition::Connected {
            codebase_host,
            away_ms: None,
        } => format!("codebase host {codebase_host} connected"),
        CodebaseHostTransition::Connected {
            codebase_host,
            away_ms: Some(away_ms),
        } => format!(
            "codebase host {codebase_host} connected again after {}",
            away_duration(*away_ms)
        ),
        CodebaseHostTransition::Disconnected {
            codebase_host,
            reason,
        } => format!(
            "codebase host {codebase_host} disconnected: {}",
            reason_text(reason)
        ),
    }
}

/// `away_ms` as an operator reads a stopwatch: hours when there are any, minutes zero-padded once
/// hours appear, seconds always two digits — `45s`, `2m 05s`, `1h 02m 05s`.
fn away_duration(away_ms: u64) -> String {
    let seconds = away_ms / 1000;
    let (hours, rest) = (seconds / 3600, seconds % 3600);
    let (minutes, secs) = (rest / 60, rest % 60);
    if hours > 0 {
        format!("{hours}h {minutes:02}m {secs:02}s")
    } else if minutes > 0 {
        format!("{minutes}m {secs:02}s")
    } else {
        format!("{secs}s")
    }
}

fn reason_text(reason: &DisconnectReason) -> String {
    match reason {
        DisconnectReason::LeftTheRoom => "left the common room".to_string(),
        DisconnectReason::DidNotAnswer(failure) => format!("did not answer: {failure}"),
    }
}

/// The activity a transition publishes on the split session itself. Its kind is
/// `AttentionRequired`: the session's own agent must act on both (stop touching the repo; resume).
pub fn codebase_connection_activity(
    subscription: &CodebaseHostSubscription,
    transition: &CodebaseHostTransition,
    at_unix_ms: u64,
) -> SessionNotification {
    SessionNotification {
        session_id: subscription.session_id.clone(),
        os_user: subscription.os_user.clone(),
        label: subscription.label.clone(),
        kind: SessionNotificationKind::AttentionRequired,
        source: SessionNotificationSource::CodebaseConnection,
        text: codebase_connection_text(transition),
        agent: None,
        question: None,
        ended: None,
        activity_status: None,
        message: None,
        activity: None,
        at_unix_ms,
        captured: None,
        passphrase: None,
    }
}

/// A cross-host watch could not follow `session_id` on `host` (the host is unreachable): the
/// `disconnected` record the watch's store keeps for that session instead of failing the whole
/// create / renew / wait. `os_user` and `label` are the watch owner's view of the session.
pub fn unreachable_host_activity(
    session_id: &str,
    os_user: &str,
    label: &str,
    host: &str,
    failure: &str,
    at_unix_ms: u64,
) -> SessionNotification {
    SessionNotification {
        session_id: session_id.to_string(),
        os_user: os_user.to_string(),
        label: label.to_string(),
        kind: SessionNotificationKind::AttentionRequired,
        source: SessionNotificationSource::CodebaseConnection,
        text: codebase_connection_text(&CodebaseHostTransition::Disconnected {
            codebase_host: host.to_string(),
            reason: DisconnectReason::DidNotAnswer(failure.to_string()),
        }),
        agent: None,
        question: None,
        ended: None,
        activity_status: None,
        message: None,
        activity: None,
        at_unix_ms,
        captured: None,
        passphrase: None,
    }
}
