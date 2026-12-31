use crate::api::project_notifications::ProjectNotificationRecord;
use crate::session_watches::SessionWatch;
use serde::{Deserialize, Serialize};
use tddy_daemon_kernel_api::api::session_notification::{
    QuestionNotice, SessionNotification, SessionNotificationKind, SessionNotificationSource,
};
use tddy_session_activity_rules::activity_filter::ActivityFilter;

/// One kind of event a watch can ask for, over the log's records.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WatchKind {
    /// A session asks a question: a pending `AskUserQuestion`, or a presenter's elicitation.
    Question,
    /// A session asks permission to run a tool.
    Permission,
    /// A session finished its turn (`Done`).
    TurnFinished,
    /// A session waits for its next prompt (`WaitingForInput` with no question).
    WaitingForInput,
    /// A session's agent wrote its operator (`tddy-tools notify`).
    AgentNotification,
    /// A session's agent ended (`#activity-wake` 1/3).
    Ended,
    /// A session sent a message — to the orchestrator itself or to another session
    /// (`#activity-wake` 5/5). Selected by sender.
    Message,
    /// A commit landed on the project's remote trunk, or a force-push rewrote it (`#orchestra`
    /// 5/9). The orchestrator's own activity: the one kind a watch may ask for on its owner's own
    /// session.
    TrunkCommit,
    /// A work item of the owner's own queue was moved (`#workqueue` 8/14). The owner's own
    /// activity, so a watch may ask for it on its owner's own session — but never for a move the
    /// owner's own agent made.
    WorkQueue,
    /// A pull request the owner subscribes to changed on GitHub. The owner's own
    /// activity: the daemon subscribes a work queue's owner to every PR assigned to one of its
    /// items, and a change — merged, closed, checks settled, reviewed — is announced to that
    /// subscriber alone.
    GithubPr,
    /// One of a session's activity items — a tool call as it starts and as it completes, with its
    /// status, tool name, input and (truncated) result. High-volume: narrowed by an
    /// [`ActivityFilter`].
    Activity,
    /// A split-repo session's codebase host disconnected or connected again. The watched
    /// session's activity, selected like any other kind — and the one a session's own agent is
    /// told through its own self-watch, so it pauses and resumes repository work.
    CodebaseConnection,
    /// A host on the watched session's hosts roster changed (`#host-roster` 8/10) — that session's
    /// own activity.
    Host,
    /// A session's agent left a turn, or came up idle (`#automations` 1/4).
    BecameIdle,
    /// A session's agent started a turn (`#automations` 1/4).
    BecameActive,
}

impl WatchKind {
    /// Every kind, in the order the tools list them.
    pub const ALL: [WatchKind; 15] = [
        WatchKind::Question,
        WatchKind::Permission,
        WatchKind::TurnFinished,
        WatchKind::WaitingForInput,
        WatchKind::AgentNotification,
        WatchKind::Ended,
        WatchKind::Message,
        WatchKind::TrunkCommit,
        WatchKind::WorkQueue,
        WatchKind::GithubPr,
        WatchKind::Activity,
        WatchKind::CodebaseConnection,
        WatchKind::Host,
        WatchKind::BecameIdle,
        WatchKind::BecameActive,
    ];

    /// The kind's name, as the tools take it.
    pub fn as_str(self) -> &'static str {
        match self {
            WatchKind::Question => "question",
            WatchKind::Permission => "permission",
            WatchKind::TurnFinished => "turn_finished",
            WatchKind::WaitingForInput => "waiting_for_input",
            WatchKind::AgentNotification => "agent_notification",
            WatchKind::Ended => "ended",
            WatchKind::Message => "message",
            WatchKind::TrunkCommit => "trunk_commit",
            WatchKind::WorkQueue => "work_queue",
            WatchKind::GithubPr => "github_pr",
            WatchKind::Activity => "activity",
            WatchKind::CodebaseConnection => "codebase_connection",
            WatchKind::Host => "host",
            WatchKind::BecameIdle => "became_idle",
            WatchKind::BecameActive => "became_active",
        }
    }

    /// The kind named `name`, or `None` for a name no kind has.
    pub fn parse(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.as_str() == name)
    }

    /// The kind `record` is, or `None` for a record no watch can ask for — among them an
    /// activity-status record carrying a question, which is the same prompt its
    /// `pending_question` record already announced.
    pub fn of(record: &ProjectNotificationRecord) -> Option<Self> {
        Self::of_parts(
            record.source,
            record.question.as_ref(),
            record.activity_status.as_deref(),
        )
    }

    /// The kind the record `notification` becomes on the project log is, as [`Self::of`] answers
    /// for that record.
    pub fn of_notification(notification: &SessionNotification) -> Option<Self> {
        Self::of_parts(
            notification.source,
            notification.question.as_ref(),
            notification.activity_status.as_deref(),
        )
    }

    fn of_parts(
        source: SessionNotificationSource,
        question: Option<&QuestionNotice>,
        activity_status: Option<&str>,
    ) -> Option<Self> {
        match source {
            SessionNotificationSource::SessionEnded => Some(Self::Ended),
            // Which watch a session waiting on its owner's key passphrase wakes is decided where an
            // orchestrator first has to see it (`#key-unlock` 7/7); until then no watch matches it.
            SessionNotificationSource::PendingPassphrase => None,
            SessionNotificationSource::Agent => Some(Self::AgentNotification),
            SessionNotificationSource::Presenter => Some(Self::Question),
            SessionNotificationSource::PendingQuestion => match question.map(|q| q.kind.as_str()) {
                Some("permission") => Some(Self::Permission),
                _ => Some(Self::Question),
            },
            SessionNotificationSource::ActivityStatus => {
                if question.is_some() {
                    return None;
                }
                match activity_status {
                    Some("Done") => Some(Self::TurnFinished),
                    Some("WaitingForInput") => Some(Self::WaitingForInput),
                    _ => None,
                }
            }
            SessionNotificationSource::AgentToolCall => Some(Self::Activity),
            SessionNotificationSource::Message => Some(Self::Message),
            SessionNotificationSource::TrunkCommit => Some(Self::TrunkCommit),
            SessionNotificationSource::WorkQueue => Some(Self::WorkQueue),
            SessionNotificationSource::GithubPr => Some(Self::GithubPr),
            SessionNotificationSource::CodebaseConnection => Some(Self::CodebaseConnection),
            SessionNotificationSource::Host => Some(Self::Host),
            SessionNotificationSource::BecameIdle => Some(Self::BecameIdle),
            SessionNotificationSource::BecameActive => Some(Self::BecameActive),
            // No watch kind asks for a capture: it is for the operator (`#hard-stop` 2/5).
            SessionNotificationSource::AgentCaptured => None,
        }
    }
}

/// Which records a watch matches: those of `session_ids`, or — with `started_by_me` — of the
/// sessions its owner started; and of `kinds` only.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WatchFilter {
    pub session_ids: Vec<String>,
    pub started_by_me: bool,
    pub kinds: Vec<WatchKind>,
    /// The `activity` filter, narrowing the watch's activity events to the calls it names;
    /// `None` for a watch that narrows by nothing. Absent from a file written before watches
    /// carried one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub activity: Option<ActivityFilter>,
}

/// Whether `watch` still owes `record`: the record is past the watch's position, was not already
/// handed and acknowledged above it ([`SessionWatch::acked_above`]), and the watch matches it.
pub(super) fn watch_owes(
    watch: &SessionWatch,
    record: &ProjectNotificationRecord,
    owner_inbox_position: u64,
) -> bool {
    record.seq > watch.position
        && !watch.acked_above.contains(&record.seq)
        && watch_matches(watch, record, owner_inbox_position)
}

/// Whether `watch` matches `record`, `owner_inbox_position` being the `seq` up to which the
/// watch's owner has read the messages addressed to it. Its session is named, or it started the
/// session, and the record is of a kind it asks for, and it is never the owner's own session —
/// bar the owner's own trunk activity. The record's project and OS user are the log read's, which
/// is the owner's.
///
/// A **message** record matches by who it is addressed to and who sent it: an inbox watch
/// ([`WatchFilter::is_inbox_of`] its owner) matches the messages addressed to its owner, whoever
/// sent them; any other watch matches by sender, through the session selection. And a message
/// addressed to the owner that the owner's inbox position has passed matches no watch — it was
/// read already, and it is delivered once (`crate::session_messages`).
pub(super) fn watch_matches(
    watch: &SessionWatch,
    record: &ProjectNotificationRecord,
    owner_inbox_position: u64,
) -> bool {
    // A watch never matches its owner's own session — except for the owner's trunk activity, which
    // is the orchestrator's own and exactly what its self-watch asks for, the moves of its own
    // work queue (bar the ones its own agent made — those are published as `Activity`, not
    // `AttentionRequired`: recorded, never delivered), and its codebase host's transitions: the
    // split session's own agent is told to pause and resume repository work.
    if record.session_id == watch.owner.session_id {
        let own_activity = match record.source {
            SessionNotificationSource::TrunkCommit => true,
            // A PR change the session subscribes to is its own activity: a self-watch of
            // kind `github_pr` reads it.
            SessionNotificationSource::GithubPr => true,
            SessionNotificationSource::CodebaseConnection => true,
            // A change of a host on its own roster is the owner's own activity (`#host-roster` 8/10).
            SessionNotificationSource::Host => true,
            SessionNotificationSource::WorkQueue => {
                record.kind == SessionNotificationKind::AttentionRequired
            }
            _ => false,
        };
        if !own_activity {
            return false;
        }
    }
    if record.source == SessionNotificationSource::Message {
        let Some(message) = &record.message else {
            return false;
        };
        let addressed_to_the_owner = message.to_session_id == watch.owner.session_id;
        if addressed_to_the_owner && record.seq <= owner_inbox_position {
            return false;
        }
        if watch.filter.is_inbox_of(&watch.owner.session_id) {
            return addressed_to_the_owner;
        }
        if !watch.filter.kinds.contains(&WatchKind::Message) {
            return false;
        }
        return watch
            .filter
            .session_ids
            .iter()
            .any(|id| id == &record.session_id)
            || (watch.filter.started_by_me
                && record.orchestrator_session_id.as_deref()
                    == Some(watch.owner.session_id.as_str()));
    }
    let selected = watch
        .filter
        .session_ids
        .iter()
        .any(|id| id == &record.session_id)
        || (watch.filter.started_by_me
            && record.orchestrator_session_id.as_deref() == Some(watch.owner.session_id.as_str()));
    let kind_matches = WatchKind::of(record).is_some_and(|kind| watch.filter.kinds.contains(&kind));
    // An `activity` filter narrows only the activity events: every other kind matches it not at
    // all, and an activity event matches it when its call passes every field.
    let activity_matches = match (&watch.filter.activity, &record.activity) {
        (Some(filter), Some(notice)) => filter.matches(notice),
        _ => true,
    };
    selected && kind_matches && activity_matches
}

#[cfg(test)]
mod trunk_commit_tests {
    use super::*;
    use crate::session_watches::WatchOwner;
    use tddy_daemon_kernel_api::api::session_notification::SessionNotificationKind;

    const ORCHESTRATOR: &str = "01a1fdd8-0000-7000-8000-00000000000a";

    fn an_orchestrators_watch(kinds: Vec<WatchKind>) -> SessionWatch {
        SessionWatch {
            watch_id: "w-1".to_string(),
            owner: WatchOwner {
                project_id: "p".to_string(),
                session_id: ORCHESTRATOR.to_string(),
                os_user: "dev".to_string(),
            },
            filter: WatchFilter {
                session_ids: vec![ORCHESTRATOR.to_string()],
                started_by_me: false,
                kinds,
                activity: None,
            },
            created_at_unix_ms: 0,
            expires_at_unix_ms: u64::MAX,
            position: 0,
            created_seq: 0,
            wake_when_idle: false,
            acked_above: Default::default(),
        }
    }

    fn a_trunk_record_of(session_id: &str) -> ProjectNotificationRecord {
        ProjectNotificationRecord {
            seq: 1,
            session_id: session_id.to_string(),
            label: "orchestrator".to_string(),
            kind: SessionNotificationKind::Activity,
            source: SessionNotificationSource::TrunkCommit,
            text: "origin/main: b Add the outbox (dev)".to_string(),
            agent: None,
            question: None,
            ended: None,
            activity_status: None,
            message: None,
            activity: None,
            at_unix_ms: 0,
            orchestrator_session_id: None,
            daemon_instance_id: None,
            origin_seq: None,
            relay_lost: 0,
        }
    }

    #[test]
    fn a_trunk_record_is_a_trunk_commit_event() {
        assert_eq!(
            WatchKind::of(&a_trunk_record_of(ORCHESTRATOR)),
            Some(WatchKind::TrunkCommit)
        );
    }

    #[test]
    fn an_orchestrators_self_watch_matches_its_own_trunk_activity() {
        let watch = an_orchestrators_watch(vec![WatchKind::TrunkCommit]);

        assert!(watch_matches(&watch, &a_trunk_record_of(ORCHESTRATOR), 0));
    }

    #[test]
    fn a_self_watch_still_matches_no_other_kind_of_its_own_session() {
        let watch = an_orchestrators_watch(vec![WatchKind::TrunkCommit, WatchKind::Ended]);
        let own_end = ProjectNotificationRecord {
            source: SessionNotificationSource::SessionEnded,
            ..a_trunk_record_of(ORCHESTRATOR)
        };

        assert!(!watch_matches(&watch, &own_end, 0));
    }

    fn a_move_record_of(
        session_id: &str,
        kind: SessionNotificationKind,
    ) -> ProjectNotificationRecord {
        ProjectNotificationRecord {
            kind,
            source: SessionNotificationSource::WorkQueue,
            text: "Work item Wire the inbox (n3) moved from position 3 to 1, by octocat"
                .to_string(),
            ..a_trunk_record_of(session_id)
        }
    }

    #[test]
    fn an_owners_work_queue_watch_matches_a_move_it_did_not_make() {
        let watch = an_orchestrators_watch(vec![WatchKind::WorkQueue]);
        let record = a_move_record_of(ORCHESTRATOR, SessionNotificationKind::AttentionRequired);

        assert!(watch_matches(&watch, &record, 0));
    }

    #[test]
    fn an_owners_work_queue_watch_never_matches_a_move_its_own_agent_made() {
        let watch = an_orchestrators_watch(vec![WatchKind::WorkQueue]);
        let own_move = a_move_record_of(ORCHESTRATOR, SessionNotificationKind::Activity);

        assert!(!watch_matches(&watch, &own_move, 0));
    }

    #[test]
    fn no_other_sessions_watch_matches_the_queues_moves() {
        let mut watch = an_orchestrators_watch(vec![WatchKind::WorkQueue]);
        watch.owner.session_id = "someone-else".to_string();
        watch.filter.session_ids = vec!["someone-else".to_string()];
        let record = a_move_record_of(ORCHESTRATOR, SessionNotificationKind::AttentionRequired);

        assert!(!watch_matches(&watch, &record, 0));
    }
}

#[cfg(test)]
mod github_pr_tests {
    //! A PR change is its subscriber's own activity, watched as `github_pr`.
    use super::*;
    use crate::session_watches::WatchOwner;
    use tddy_daemon_kernel_api::api::session_notification::SessionNotificationKind;

    const ORCHESTRATOR: &str = "01a1fdd8-0000-7000-8000-00000000000a";

    fn a_self_watch_of(kinds: Vec<WatchKind>) -> SessionWatch {
        SessionWatch {
            watch_id: "w-1".to_string(),
            owner: WatchOwner {
                project_id: "p".to_string(),
                session_id: ORCHESTRATOR.to_string(),
                os_user: "dev".to_string(),
            },
            filter: WatchFilter {
                session_ids: vec![ORCHESTRATOR.to_string()],
                started_by_me: false,
                kinds,
                activity: None,
            },
            created_at_unix_ms: 0,
            expires_at_unix_ms: u64::MAX,
            position: 0,
            created_seq: 0,
            wake_when_idle: false,
            acked_above: Default::default(),
        }
    }

    fn a_pr_record_of(session_id: &str) -> ProjectNotificationRecord {
        ProjectNotificationRecord {
            seq: 1,
            session_id: session_id.to_string(),
            label: "orchestrator".to_string(),
            kind: SessionNotificationKind::Activity,
            source: SessionNotificationSource::GithubPr,
            text: "acme/app#42 (Add login): checks failed: lint".to_string(),
            agent: None,
            question: None,
            ended: None,
            activity_status: None,
            message: None,
            activity: None,
            at_unix_ms: 0,
            orchestrator_session_id: None,
            daemon_instance_id: None,
            origin_seq: None,
            relay_lost: 0,
        }
    }

    #[test]
    fn github_pr_is_a_kind_the_tools_take() {
        assert_eq!(WatchKind::parse("github_pr"), Some(WatchKind::GithubPr));
    }

    #[test]
    fn a_pr_record_is_a_github_pr_event() {
        assert_eq!(
            WatchKind::of(&a_pr_record_of(ORCHESTRATOR)),
            Some(WatchKind::GithubPr)
        );
    }

    #[test]
    fn a_self_watch_matches_its_own_pr_activity() {
        let watch = a_self_watch_of(vec![WatchKind::GithubPr]);

        assert!(watch_matches(&watch, &a_pr_record_of(ORCHESTRATOR), 0));
    }

    #[test]
    fn no_other_sessions_watch_matches_a_subscribers_pr_activity() {
        let mut watch = a_self_watch_of(vec![WatchKind::GithubPr]);
        watch.owner.session_id = "someone-else".to_string();
        watch.filter.session_ids = vec!["someone-else".to_string()];

        assert!(!watch_matches(&watch, &a_pr_record_of(ORCHESTRATOR), 0));
    }
}

#[cfg(test)]
mod codebase_connection_tests {
    //! A codebase-host transition is the split session's own activity, watched as
    //! `codebase_connection` by whoever watches that session.
    use super::*;
    use crate::session_watches::WatchOwner;
    use tddy_daemon_kernel_api::api::session_notification::SessionNotificationKind;

    const ORCHESTRATOR: &str = "01a1fdd8-0000-7000-8000-00000000000a";
    const SPLIT_SESSION: &str = "01a1fdd8-0000-7000-8000-0000000000c1";

    fn an_orchestrator_watching(session_id: &str, kinds: Vec<WatchKind>) -> SessionWatch {
        SessionWatch {
            watch_id: "w-1".to_string(),
            owner: WatchOwner {
                project_id: "p".to_string(),
                session_id: ORCHESTRATOR.to_string(),
                os_user: "dev".to_string(),
            },
            filter: WatchFilter {
                session_ids: vec![session_id.to_string()],
                started_by_me: false,
                kinds,
                activity: None,
            },
            created_at_unix_ms: 0,
            expires_at_unix_ms: u64::MAX,
            position: 0,
            created_seq: 0,
            wake_when_idle: false,
            acked_above: Default::default(),
        }
    }

    fn a_disconnect_of(session_id: &str) -> ProjectNotificationRecord {
        ProjectNotificationRecord {
            seq: 1,
            session_id: session_id.to_string(),
            label: "tddy-coder".to_string(),
            kind: SessionNotificationKind::AttentionRequired,
            source: SessionNotificationSource::CodebaseConnection,
            text: "codebase host mac-studio disconnected".to_string(),
            agent: None,
            question: None,
            ended: None,
            activity_status: None,
            message: None,
            activity: None,
            at_unix_ms: 0,
            orchestrator_session_id: None,
            daemon_instance_id: None,
            origin_seq: None,
            relay_lost: 0,
        }
    }

    fn a_host_change_for(owner_session_id: &str) -> ProjectNotificationRecord {
        ProjectNotificationRecord {
            source: SessionNotificationSource::Host,
            text: "host ada/devbox (coder) shutdown extended to 18:30 (was 17:30)".to_string(),
            ..a_disconnect_of(owner_session_id)
        }
    }

    #[test]
    fn host_is_a_kind_the_tools_take_and_a_host_record_is_a_host_event() {
        assert_eq!(WatchKind::parse("host"), Some(WatchKind::Host));
        assert_eq!(
            WatchKind::of(&a_host_change_for(ORCHESTRATOR)),
            Some(WatchKind::Host)
        );
    }

    #[test]
    fn the_roster_owners_self_watch_on_host_hears_its_hosts_and_a_watch_on_other_kinds_does_not() {
        // The orchestrator owns the roster: a host change is its own activity.
        let on_host = an_orchestrator_watching(ORCHESTRATOR, vec![WatchKind::Host]);
        let on_messages = an_orchestrator_watching(ORCHESTRATOR, vec![WatchKind::Message]);

        assert!(watch_matches(&on_host, &a_host_change_for(ORCHESTRATOR), 0));
        assert!(!watch_matches(
            &on_messages,
            &a_host_change_for(ORCHESTRATOR),
            0
        ));
    }

    #[test]
    fn codebase_connection_is_a_kind_the_tools_take() {
        assert_eq!(
            WatchKind::parse("codebase_connection"),
            Some(WatchKind::CodebaseConnection)
        );
    }

    #[test]
    fn a_codebase_host_record_is_a_codebase_connection_event() {
        assert_eq!(
            WatchKind::of(&a_disconnect_of(SPLIT_SESSION)),
            Some(WatchKind::CodebaseConnection)
        );
    }

    #[test]
    fn a_watch_on_the_split_session_matches_its_codebase_host_transitions() {
        let watch = an_orchestrator_watching(SPLIT_SESSION, vec![WatchKind::CodebaseConnection]);

        assert!(watch_matches(&watch, &a_disconnect_of(SPLIT_SESSION), 0));
    }

    #[test]
    fn the_split_sessions_own_agent_hears_its_codebase_host_transitions() {
        // The session's inbox self-watch: its own agent is told to pause / resume repo work.
        let mut watch =
            an_orchestrator_watching(SPLIT_SESSION, vec![WatchKind::CodebaseConnection]);
        watch.owner.session_id = SPLIT_SESSION.to_string();

        assert!(watch_matches(&watch, &a_disconnect_of(SPLIT_SESSION), 0));
    }

    #[test]
    fn a_watch_on_another_session_does_not_match() {
        let watch = an_orchestrator_watching("someone-else", vec![WatchKind::CodebaseConnection]);

        assert!(!watch_matches(&watch, &a_disconnect_of(SPLIT_SESSION), 0));
    }
}
