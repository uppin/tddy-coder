//! Acceptance: a session's agent crossing between active and idle is published as an event —
//! `became_active` / `became_idle` — by the `ReportSessionStatus` handler (`#automations` 1/4).
//!
//! The path under test is the real handler over a real session directory, publishing onto a real
//! bus with a recorder on it: what the recorder received is the behaviour. The status the session's
//! `.session.yaml` holds before the report is the "previous" status.
//!
//! PRD: docs/ft/daemon/project-concept.md § Session idle and active events

use std::path::Path;
use std::sync::Arc;

use pretty_assertions::assert_eq;
use tddy_core::session_metadata::write_session_metadata_on;
use tddy_core::testing::a_session_metadata;
use tddy_daemon_kernel::session_notification::{SessionNotification, SessionNotificationSource};
use tddy_daemon_kernel::AgentActivityHub;
use tddy_rpc::{Request, Status};
use tddy_service_interface::proto::activity::{ActivityService as _, ReportSessionStatusRequest};
use tddy_session_activity::session_notifications::{
    RecordingSessionNotificationSubscriber, SessionNotificationBus,
};
use tddy_session_activity::{
    ActivityPorts, ActivityServiceImpl, NoSessionDeltaStores, SessionLabels,
};

const OS_USER: &str = "ada";
const SESSION_ID: &str = "01900000-0000-7000-8000-AABB00000701";
const HOOK_TOKEN: &str = "tok-idle-transitions";
const LABEL: &str = "main";

// ── the host under test ──────────────────────────────────────────────────────────────────────

struct EverySessionIsLabelled;

impl SessionLabels for EverySessionIsLabelled {
    fn label_for(&self, _sessions_base: &Path, _session_id: &str) -> String {
        LABEL.to_string()
    }
}

/// One daemon host holding one claude-cli session, with a recorder on its notification bus.
struct AnActivityHost {
    _data_dir: tempfile::TempDir,
    service: ActivityServiceImpl,
    bus_received: Arc<RecordingSessionNotificationSubscriber>,
}

impl AnActivityHost {
    /// A host whose one claude-cli session last reported `status` (`None`: it never reported).
    fn holding_a_session_that_last_reported(status: Option<&str>) -> Self {
        let data_dir = tempfile::tempdir().expect("a temporary data dir");
        write_session(data_dir.path(), status);
        let bus_received = Arc::new(RecordingSessionNotificationSubscriber::new());
        let bus = SessionNotificationBus::new().with_subscriber(Arc::clone(&bus_received));
        let service = ActivityServiceImpl::new(ActivityPorts {
            fs: Arc::new(tddy_fs_testing::DiskFs),
            os_users: Arc::new(|_token: &str| {
                Err(Status::unauthenticated(
                    "no session token is presented on the hook path",
                ))
            }),
            tddy_data_dir: data_dir.path().to_path_buf(),
            activity: Arc::new(AgentActivityHub::default()),
            user_dirs: Arc::new(tddy_daemon_kernel::user_paths::OsUserDirs),
            conversation_frames: Arc::new(
                tddy_daemon_kernel::conversation_frames::ConversationFrames::default(),
            ),
            notifications: Some(Arc::new(bus)),
            session_labels: Arc::new(EverySessionIsLabelled),
            deltas: Arc::new(NoSessionDeltaStores),
            daemon_instance_id: "host-a".to_string(),
            usage_bindings: Arc::new(|_spec: &str| None),
            wants_activity: None,
        })
        .with_agents(Arc::new(
            tddy_coding_agent_specs::CodingAgentRegistry::builtin()
                .expect("the built-in specs form a registry"),
        ));
        Self {
            _data_dir: data_dir,
            service,
            bus_received,
        }
    }

    /// The session's hook reports `status`, and the daemon accepts it.
    async fn reports(&self, status: &str) {
        self.service
            .report_session_status(Request::direct(ReportSessionStatusRequest {
                session_id: SESSION_ID.to_string(),
                hook_token: HOOK_TOKEN.to_string(),
                os_user: OS_USER.to_string(),
                status: status.to_string(),
                ..Default::default()
            }))
            .await
            .unwrap_or_else(|e| panic!("the {status} report is accepted: {e:?}"));
    }

    /// The transitions the bus received, in order.
    fn transitions_published(&self) -> Vec<TransitionSeen> {
        self.bus_received
            .received()
            .iter()
            .filter_map(TransitionSeen::of)
            .collect()
    }

    fn sources_published(&self) -> Vec<SessionNotificationSource> {
        self.bus_received
            .received()
            .iter()
            .map(|n| n.source)
            .collect()
    }
}

fn write_session(data_dir: &Path, activity_status: Option<&str>) {
    let session_dir = data_dir.join("sessions").join(SESSION_ID);
    std::fs::create_dir_all(&session_dir).expect("the session dir");
    let mut meta = a_session_metadata()
        .with_session_id(SESSION_ID)
        .with_project_id("a-project")
        .with_session_type("claude-cli")
        .with_hook_token(HOOK_TOKEN)
        .with_repo_path(format!("/home/{OS_USER}/{LABEL}"))
        .build();
    meta.activity_status = activity_status.map(str::to_string);
    write_session_metadata_on(&tddy_fs_testing::DiskFs, &session_dir, &meta)
        .expect("the session's .session.yaml");
}

/// One transition as the bus received it: which way, for which session, and the status reported.
#[derive(Debug, Clone, PartialEq, Eq)]
struct TransitionSeen {
    source: SessionNotificationSource,
    session_id: String,
    activity_status: Option<String>,
}

impl TransitionSeen {
    fn of(notification: &SessionNotification) -> Option<Self> {
        matches!(
            notification.source,
            SessionNotificationSource::BecameIdle | SessionNotificationSource::BecameActive
        )
        .then(|| Self {
            source: notification.source,
            session_id: notification.session_id.clone(),
            activity_status: notification.activity_status.clone(),
        })
    }
}

fn became(source: SessionNotificationSource, reported: &str) -> TransitionSeen {
    TransitionSeen {
        source,
        session_id: SESSION_ID.to_string(),
        activity_status: Some(reported.to_string()),
    }
}

// ── the behaviour ────────────────────────────────────────────────────────────────────────────

#[tokio::test]
async fn a_turn_starting_publishes_became_active() {
    // Given
    let host = AnActivityHost::holding_a_session_that_last_reported(Some("Done"));

    // When
    host.reports("Running").await;

    // Then
    assert_eq!(
        host.transitions_published(),
        vec![became(SessionNotificationSource::BecameActive, "Running")]
    );
}

#[tokio::test]
async fn a_turn_ending_publishes_became_idle_beside_its_done_notification() {
    // Given
    let host = AnActivityHost::holding_a_session_that_last_reported(Some("Running"));

    // When
    host.reports("Done").await;

    // Then
    assert_eq!(
        host.sources_published(),
        vec![
            SessionNotificationSource::ActivityStatus,
            SessionNotificationSource::BecameIdle,
        ],
        "the Done notification first, then the transition"
    );
    assert_eq!(
        host.transitions_published(),
        vec![became(SessionNotificationSource::BecameIdle, "Done")]
    );
}

#[tokio::test]
async fn a_session_coming_up_publishes_became_idle() {
    // Given
    let host = AnActivityHost::holding_a_session_that_last_reported(None);

    // When
    host.reports("Started").await;

    // Then
    assert_eq!(
        host.transitions_published(),
        vec![became(SessionNotificationSource::BecameIdle, "Started")]
    );
}

#[tokio::test]
async fn a_report_that_stays_active_publishes_no_transition() {
    // Given
    let host = AnActivityHost::holding_a_session_that_last_reported(Some("Running"));

    // When
    host.reports("ExecutingTool").await;

    // Then
    assert_eq!(host.transitions_published(), vec![]);
}

#[tokio::test]
async fn a_report_that_stays_idle_publishes_no_transition() {
    // Given
    let host = AnActivityHost::holding_a_session_that_last_reported(Some("Done"));

    // When
    host.reports("WaitingForInput").await;

    // Then
    assert_eq!(host.transitions_published(), vec![]);
}

#[tokio::test]
async fn an_ended_agent_publishes_no_transition() {
    // Given
    let host = AnActivityHost::holding_a_session_that_last_reported(Some("Running"));

    // When
    host.reports("Ended").await;

    // Then
    assert_eq!(host.transitions_published(), vec![]);
}

#[tokio::test]
async fn a_full_turn_publishes_active_then_idle() {
    // Given
    let host = AnActivityHost::holding_a_session_that_last_reported(Some("Started"));

    // When
    host.reports("Running").await;
    host.reports("ExecutingTool").await;
    host.reports("Running").await;
    host.reports("Done").await;

    // Then
    assert_eq!(
        host.transitions_published(),
        vec![
            became(SessionNotificationSource::BecameActive, "Running"),
            became(SessionNotificationSource::BecameIdle, "Done"),
        ]
    );
}
