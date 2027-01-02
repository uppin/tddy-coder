//! Which lifecycle a session's notification records on its item.

use tddy_daemon_kernel_api::api::session_notification::{
    SessionNotification, SessionNotificationSource,
};
use tddy_work_queue_rules::item_signals::SessionLifecycle;

/// The `kind` of a pending question that is a tool-permission prompt.
const PERMISSION_QUESTION_KIND: &str = "permission";

/// The lifecycle `notification` says its session entered, or `None` for a notification that says
/// nothing about it — every other source, and in particular the queue's own `WorkQueue` ones, so
/// announcing a change never feeds back into a change.
///
/// An end with no exit code (the agent was signalled or terminated, not exited) counts as failed:
/// no clean exit was observed.
pub fn lifecycle_of(notification: &SessionNotification) -> Option<SessionLifecycle> {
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
