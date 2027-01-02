//! Which lifecycle a session's notification records on its item.

use tddy_daemon_kernel_api::api::session_notification::{
    SessionNotification, SessionNotificationSource,
};
use tddy_session_activity_rules::hook_status::SessionActivityStatus;
use tddy_session_activity_rules::usage_limit::{resets_at_in, resets_at_unix_ms};
use tddy_work_queue_rules::item_signals::SessionLifecycle;

/// The `kind` of a pending question that is a tool-permission prompt.
const PERMISSION_QUESTION_KIND: &str = "permission";

/// The lifecycle `notification` says its session entered, or `None` for a notification that says
/// nothing about it — every other source, and in particular the queue's own `WorkQueue` ones, so
/// announcing a change never feeds back into a change.
///
/// A usage-limited stop (`#queue-truth` 8/12) is the `UsageLimited` status notification, whose text
/// carries the reset time. The idle crossing that same status makes says nothing: it would record
/// the session idle right over the limit.
///
/// An end with no exit code (the agent was signalled or terminated, not exited) counts as failed:
/// no clean exit was observed.
pub fn lifecycle_of(notification: &SessionNotification) -> Option<SessionLifecycle> {
    lifecycle_of_in(notification, &host_utc_offset_secs)
}

/// [`lifecycle_of`] with `utc_offset_at`, the UTC offset of the clock the agent's reset time is read
/// in at an instant — the session's host's, since the agent prints its own local time. With no
/// offset, a usage limit names no instant.
fn lifecycle_of_in(
    notification: &SessionNotification,
    utc_offset_at: &dyn Fn(u64) -> Option<i32>,
) -> Option<SessionLifecycle> {
    match notification.source {
        SessionNotificationSource::PendingQuestion => {
            let is_permission = notification
                .question
                .as_ref()
                .is_some_and(|question| question.kind == PERMISSION_QUESTION_KIND);
            Some(if is_permission {
                SessionLifecycle::WaitingOnPermission
            } else {
                SessionLifecycle::WaitingOnQuestion
            })
        }
        SessionNotificationSource::ActivityStatus if reports_a_usage_limit(notification) => {
            let resets_at = resets_at_in(&notification.text);
            let resets_at_unix_ms = resets_at.as_deref().and_then(|time| {
                let offset = utc_offset_at(notification.at_unix_ms)?;
                resets_at_unix_ms(time, notification.at_unix_ms, offset)
            });
            Some(SessionLifecycle::UsageLimited {
                resets_at,
                resets_at_unix_ms,
            })
        }
        SessionNotificationSource::BecameIdle if reports_a_usage_limit(notification) => None,
        SessionNotificationSource::BecameIdle => Some(SessionLifecycle::IdleAfterTurn),
        SessionNotificationSource::BecameActive => Some(SessionLifecycle::Running),
        SessionNotificationSource::SessionEnded => {
            notification
                .ended
                .as_ref()
                .map(|ended| SessionLifecycle::Ended {
                    outcome: ended.outcome.clone(),
                    failed: ended.exit_code != Some(0),
                })
        }
        _ => None,
    }
}

/// The UTC offset of the host's local clock at `at_unix_ms`, or `None` where it cannot be read.
#[cfg(unix)]
fn host_utc_offset_secs(at_unix_ms: u64) -> Option<i32> {
    let seconds = libc::time_t::try_from(at_unix_ms / 1000).ok()?;
    // SAFETY: `localtime_r` reads `seconds` and fully initialises `broken_down` when it succeeds; a
    // zeroed `tm` is a valid value of the plain-data struct to hand it.
    let broken_down = unsafe {
        let mut broken_down: libc::tm = std::mem::zeroed();
        if libc::localtime_r(&seconds, &mut broken_down).is_null() {
            return None;
        }
        broken_down
    };
    i32::try_from(broken_down.tm_gmtoff).ok()
}

#[cfg(not(unix))]
fn host_utc_offset_secs(_at_unix_ms: u64) -> Option<i32> {
    None
}

/// Whether the status `notification` was raised for is `UsageLimited`.
fn reports_a_usage_limit(notification: &SessionNotification) -> bool {
    notification.activity_status.as_deref() == Some(SessionActivityStatus::UsageLimited.as_wire())
}

#[cfg(test)]
mod tests {
    use tddy_daemon_kernel_api::api::session_notification::{
        QuestionNotice, SessionEndNotice, SessionNotificationKind,
    };

    use super::*;

    fn notification(source: SessionNotificationSource) -> SessionNotification {
        SessionNotification {
            session_id: "s-1".to_string(),
            os_user: "ada".to_string(),
            label: "s-1".to_string(),
            kind: SessionNotificationKind::Activity,
            source,
            text: String::new(),
            agent: None,
            question: None,
            ended: None,
            captured: None,
            activity_status: None,
            message: None,
            activity: None,
            passphrase: None,
            at_unix_ms: 1,
        }
    }

    fn question_of_kind(kind: &str) -> QuestionNotice {
        QuestionNotice {
            kind: kind.to_string(),
            ..Default::default()
        }
    }

    fn ended(exit_code: Option<i32>) -> SessionNotification {
        SessionNotification {
            ended: Some(SessionEndNotice {
                outcome: "the outcome".to_string(),
                exit_code,
            }),
            ..notification(SessionNotificationSource::SessionEnded)
        }
    }

    #[test]
    fn a_permission_question_is_a_wait_on_permission() {
        let pending = SessionNotification {
            question: Some(question_of_kind("permission")),
            ..notification(SessionNotificationSource::PendingQuestion)
        };

        assert_eq!(
            lifecycle_of(&pending),
            Some(SessionLifecycle::WaitingOnPermission)
        );
    }

    #[test]
    fn any_other_question_is_a_wait_on_a_question() {
        let pending = SessionNotification {
            question: Some(question_of_kind("select")),
            ..notification(SessionNotificationSource::PendingQuestion)
        };

        assert_eq!(
            lifecycle_of(&pending),
            Some(SessionLifecycle::WaitingOnQuestion)
        );
    }

    #[test]
    fn leaving_and_starting_a_turn_are_idle_and_running() {
        assert_eq!(
            lifecycle_of(&notification(SessionNotificationSource::BecameIdle)),
            Some(SessionLifecycle::IdleAfterTurn)
        );
        assert_eq!(
            lifecycle_of(&notification(SessionNotificationSource::BecameActive)),
            Some(SessionLifecycle::Running)
        );
    }

    fn stopped_by_a_usage_limit(
        source: SessionNotificationSource,
        text: &str,
    ) -> SessionNotification {
        SessionNotification {
            text: text.to_string(),
            activity_status: Some("UsageLimited".to_string()),
            ..notification(source)
        }
    }

    #[test]
    fn a_usage_limited_status_is_a_stop_by_a_usage_limit_with_its_reset_time() {
        let limited = stopped_by_a_usage_limit(
            SessionNotificationSource::ActivityStatus,
            "⛔ Session s-1: Claude Code stopped by a usage limit — resets 15:00",
        );

        // 2027-01-01 12:00:00 UTC, read at UTC: 15:00 is three hours on.
        let limited = SessionNotification {
            at_unix_ms: 1_798_804_800_000,
            ..limited
        };

        assert_eq!(
            lifecycle_of_in(&limited, &|_| Some(0)),
            Some(SessionLifecycle::UsageLimited {
                resets_at: Some("15:00".to_string()),
                resets_at_unix_ms: Some(1_798_815_600_000),
            })
        );
    }

    #[test]
    fn a_usage_limit_that_names_no_reset_has_none() {
        let limited = stopped_by_a_usage_limit(
            SessionNotificationSource::ActivityStatus,
            "⛔ Session s-1: Claude Code stopped by a usage limit.",
        );

        assert_eq!(
            lifecycle_of_in(&limited, &|_| Some(0)),
            Some(SessionLifecycle::UsageLimited {
                resets_at: None,
                resets_at_unix_ms: None,
            })
        );
    }

    #[test]
    fn a_reset_time_on_a_clock_that_cannot_be_read_names_no_instant() {
        let limited = stopped_by_a_usage_limit(
            SessionNotificationSource::ActivityStatus,
            "⛔ Session s-1: Claude Code stopped by a usage limit — resets 15:00",
        );

        assert_eq!(
            lifecycle_of_in(&limited, &|_| None),
            Some(SessionLifecycle::UsageLimited {
                resets_at: Some("15:00".to_string()),
                resets_at_unix_ms: None,
            })
        );
    }

    #[test]
    fn the_idle_crossing_of_a_usage_limit_does_not_record_the_session_idle() {
        let crossing = stopped_by_a_usage_limit(
            SessionNotificationSource::BecameIdle,
            "Session s-1: agent is idle",
        );

        assert_eq!(lifecycle_of(&crossing), None);
    }

    #[test]
    fn an_end_fails_unless_the_agent_exited_with_code_zero() {
        let outcome = |failed| SessionLifecycle::Ended {
            outcome: "the outcome".to_string(),
            failed,
        };

        assert_eq!(lifecycle_of(&ended(Some(0))), Some(outcome(false)));
        assert_eq!(lifecycle_of(&ended(Some(3))), Some(outcome(true)));
        assert_eq!(lifecycle_of(&ended(None)), Some(outcome(true)));
    }

    #[test]
    fn an_end_without_its_notice_says_nothing() {
        let bare = notification(SessionNotificationSource::SessionEnded);

        assert_eq!(lifecycle_of(&bare), None);
    }

    #[test]
    fn every_other_source_says_nothing_and_the_queues_own_never_feeds_back() {
        for source in [
            SessionNotificationSource::ActivityStatus,
            SessionNotificationSource::AgentToolCall,
            SessionNotificationSource::Presenter,
            SessionNotificationSource::Agent,
            SessionNotificationSource::PendingPassphrase,
            SessionNotificationSource::Message,
            SessionNotificationSource::TrunkCommit,
            SessionNotificationSource::WorkQueue,
            SessionNotificationSource::GithubPr,
            SessionNotificationSource::CodebaseConnection,
            SessionNotificationSource::Host,
            SessionNotificationSource::AgentCaptured,
        ] {
            assert_eq!(lifecycle_of(&notification(source)), None, "{source:?}");
        }
    }
}
