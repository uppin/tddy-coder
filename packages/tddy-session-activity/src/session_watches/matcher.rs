use crate::api::project_notifications::ProjectNotificationRecord;
use crate::api::session_watches::{SessionWatch, WatchKind};
use tddy_daemon_kernel_api::api::session_notification::{
    SessionNotificationKind, SessionNotificationSource,
};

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
    // A hook-relay record says the watched session's events cannot arrive (or arrived late): every
    // watch of the session is told, whatever kinds it asks for — except the session's own, whose
    // agent can do nothing about its relay and is never told of it unless it asks.
    let kind_matches = (record.source == SessionNotificationSource::HookRelay
        && watch.owner.session_id != record.session_id)
        || WatchKind::of(record).is_some_and(|kind| watch.filter.kinds.contains(&kind));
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
    use crate::api::session_watches::{WatchFilter, WatchOwner};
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
    use crate::api::session_watches::{WatchFilter, WatchOwner};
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
    use crate::api::session_watches::{WatchFilter, WatchOwner};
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

#[cfg(test)]
mod hook_relay_tests {
    //! A target session's hook relay stalling is told to every watch of that session: the events
    //! the watch waits for cannot arrive.
    use super::*;
    use crate::api::session_watches::{WatchFilter, WatchOwner};
    use tddy_daemon_kernel_api::api::session_notification::SessionNotificationKind;

    const ORCHESTRATOR: &str = "01a29ab0-23a3-72c0-b565-7f7058cd660c";
    const TARGET_SESSION: &str = "01a2b135-e3d6-7f73-8e1c-4b2e1fc5505b";

    fn an_orchestrator_watching(session_id: &str, kinds: Vec<WatchKind>) -> SessionWatch {
        SessionWatch {
            watch_id: "w-relay".to_string(),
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

    fn a_stalled_relay_of(session_id: &str) -> ProjectNotificationRecord {
        ProjectNotificationRecord {
            seq: 44_944,
            session_id: session_id.to_string(),
            label: "Restructure engine fixes + CI PRs".to_string(),
            kind: SessionNotificationKind::AttentionRequired,
            source: SessionNotificationSource::HookRelay,
            text: "events of this session are not arriving: its hook log is stalled at byte \
                   102467512 of 106301356"
                .to_string(),
            agent: None,
            question: None,
            ended: None,
            activity_status: None,
            message: None,
            activity: None,
            at_unix_ms: 1_798_813_664_000,
            orchestrator_session_id: None,
            daemon_instance_id: None,
            origin_seq: None,
            relay_lost: 0,
        }
    }

    #[test]
    fn hook_relay_is_a_kind_the_tools_take_and_a_relay_record_is_a_hook_relay_event() {
        assert_eq!(
            (
                WatchKind::parse("hook_relay"),
                WatchKind::of(&a_stalled_relay_of(TARGET_SESSION)),
            ),
            (Some(WatchKind::HookRelay), Some(WatchKind::HookRelay))
        );
    }

    #[test]
    fn a_watch_on_messages_and_questions_of_a_target_session_hears_its_relay_stall() {
        // The orchestrator's watch of 2027-01-01 asked for these kinds only.
        let watch = an_orchestrator_watching(
            TARGET_SESSION,
            vec![
                WatchKind::Message,
                WatchKind::Question,
                WatchKind::Permission,
                WatchKind::Ended,
                WatchKind::WaitingForInput,
            ],
        );

        assert!(watch_matches(
            &watch,
            &a_stalled_relay_of(TARGET_SESSION),
            0
        ));
    }

    #[test]
    fn a_watch_on_another_session_does_not_hear_the_relay_stall() {
        let watch = an_orchestrator_watching("01a2af0f-bb52-7fa2-b483-3970c869cba7", vec![]);

        assert!(!watch_matches(
            &watch,
            &a_stalled_relay_of(TARGET_SESSION),
            0
        ));
    }

    #[test]
    fn the_target_sessions_own_watch_of_other_kinds_does_not_hear_its_relay_stall() {
        // Its inbox self-watch: its agent can do nothing about the relay.
        let mut watch = an_orchestrator_watching(TARGET_SESSION, vec![WatchKind::Message]);
        watch.owner.session_id = TARGET_SESSION.to_string();

        assert!(!watch_matches(
            &watch,
            &a_stalled_relay_of(TARGET_SESSION),
            0
        ));
    }
}
