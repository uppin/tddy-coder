//! The publisher turns roster updates and start/stop task endings into `host` notifications for the
//! roster's owner: a manual add (and not an automatic entry appearing), a lifecycle task's end, a
//! change made outside tddy seen on the next poll.
//!
//! A real `HostRoster` (fakes behind it, manual clock), a real `TaskRegistry`, a real
//! `SessionNotificationBus` with a recording subscriber.
//!
//! Feature: docs/ft/daemon/1-WIP/PRD-2026-12-04-host-roster-host-activities.md

/// The fixture `tddy-host-roster`'s own suites build on.
#[path = "../../../tests/support/mod.rs"]
mod support;

use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use support::*;
use tddy_daemon_kernel::session_notification::{SessionNotification, SessionNotificationSource};
use tddy_host_roster::activity::{HostActivityPublisher, SessionOwners};
use tddy_host_roster_api::api::roster_values::RosterHostKind;
use tddy_host_service::host_lifecycle::{HostPower, HOST_STOP_TASK_KIND};
use tddy_session_activity::session_notifications::{
    RecordingSessionNotificationSubscriber, SessionNotificationBus,
};
use tddy_task::{
    TaskBody, TaskContext, TaskLabels, TaskRegistry, TaskSpec, TaskStatus, LABEL_HOST,
};

struct AdaOwnsTheOrchestrator;

impl SessionOwners for AdaOwnsTheOrchestrator {
    fn owner_of(&self, session_id: &str) -> Option<(String, String)> {
        (session_id == SESSION).then(|| ("ada".to_string(), "orchestrator".to_string()))
    }
}

struct EndsWith(TaskStatus);

#[async_trait]
impl TaskBody for EndsWith {
    async fn run(self: Box<Self>, _ctx: TaskContext) -> TaskStatus {
        self.0
    }
}

type Notices = RecordingSessionNotificationSubscriber;

fn publishing(
    world: &ARoster,
) -> (
    Arc<tddy_host_roster::HostRoster>,
    Arc<Notices>,
    tokio::task::JoinHandle<()>,
    TaskRegistry,
) {
    // The real registry: the publisher hears a task's ending from its `Updated` event.
    let tasks = TaskRegistry::new();
    let roster =
        Arc::new(world.roster_holding(tddy_fs_testing::disk_fs(), Arc::new(tasks.clone())));
    let notices = Arc::new(Notices::new());
    let bus = Arc::new(SessionNotificationBus::new().with_subscriber(notices.clone()));
    let task = HostActivityPublisher::new(
        roster.clone(),
        Arc::new(tasks.clone()),
        bus,
        Arc::new(AdaOwnsTheOrchestrator),
    )
    .spawn();
    (roster, notices, task, tasks)
}

fn host_notices(notices: &Notices) -> Vec<SessionNotification> {
    notices
        .received()
        .into_iter()
        .filter(|n| n.source == SessionNotificationSource::Host)
        .collect()
}

async fn texts_eventually(notices: &Notices, count: usize) -> Vec<String> {
    tokio::time::timeout(Duration::from_secs(10), async {
        loop {
            let texts: Vec<String> = host_notices(notices)
                .iter()
                .map(|n| n.text.clone())
                .collect();
            if texts.len() >= count {
                return texts;
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
    })
    .await
    .expect("the notices arrive")
}

#[tokio::test]
async fn a_manual_add_emits_added_manually_and_an_automatic_entry_appearing_emits_nothing() {
    // Given
    let world = a_roster_world(
        TheSessions::default(),
        TheDirectory::default().knowing(BUILD_BOX, "build-box", RosterHostKind::Ssh),
        TheLifecycles::default(),
        TheDisks::default()
            .with(BUILD_BOX, 400 * GIB, 1000 * GIB)
            .with(DEVBOX, 400 * GIB, 1000 * GIB),
    );
    let (roster, notices, task, _) = publishing(&world);
    roster.view(&ada(), SESSION).await.expect("first view");

    // When — a child lands on the devbox (automatic), then build-box is added by hand
    world.sessions.set(
        SESSION,
        vec![an_auto_host(DEVBOX, RosterHostKind::Coder, "child-a")],
    );
    roster
        .refresh_now(&ada(), SESSION)
        .await
        .expect("refreshed");
    roster.add(&ada(), SESSION, BUILD_BOX).await.expect("added");
    let texts = texts_eventually(&notices, 1).await;

    // Then — exactly one notice, for the manual add, addressed to the roster's owner
    assert_eq!(
        texts,
        vec!["host build-box (ssh) added to the roster".to_string()]
    );
    let notice = host_notices(&notices)[0].clone();
    assert_eq!(
        (notice.session_id.as_str(), notice.os_user.as_str()),
        (SESSION, "ada")
    );
    task.abort();
}

#[tokio::test]
async fn a_lifecycle_task_ending_emits_finished_or_failed_with_the_task_id() {
    // Given — the devbox is on the roster
    let world = a_roster_world(
        TheSessions::default().with(
            SESSION,
            vec![an_auto_host(DEVBOX, RosterHostKind::Coder, "child-a")],
        ),
        TheDirectory::default(),
        TheLifecycles::default().with(DEVBOX, HostPower::Running, None),
        TheDisks::default().with(DEVBOX, 400 * GIB, 1000 * GIB),
    );
    let (roster, notices, task, tasks) = publishing(&world);
    roster.view(&ada(), SESSION).await.expect("first view");

    // When — a stop task for it fails
    let mut labels = TaskLabels::default();
    labels.0.insert(LABEL_HOST.to_string(), DEVBOX.to_string());
    let stop = tasks
        .spawn_with(
            EndsWith(TaskStatus::Failed {
                message: "coder exited with status 1".to_string(),
            }),
            TaskSpec {
                kind: HOST_STOP_TASK_KIND.to_string(),
                session_id: SESSION.to_string(),
                labels,
                with_log: true,
                ..Default::default()
            },
        )
        .await;
    let texts = texts_eventually(&notices, 1).await;

    // Then
    assert_eq!(
        texts,
        vec![format!(
            "host devbox (coder) stop task {} failed: coder exited with status 1",
            stop.id.0
        )]
    );
    task.abort();
}

#[tokio::test]
async fn a_change_made_outside_tddy_is_seen_on_the_next_poll() {
    // Given — running, no deadline
    let world = a_roster_world(
        TheSessions::default().with(
            SESSION,
            vec![an_auto_host(DEVBOX, RosterHostKind::Coder, "child-a")],
        ),
        TheDirectory::default(),
        TheLifecycles::default().with(DEVBOX, HostPower::Running, None),
        TheDisks::default().with(DEVBOX, 400 * GIB, 1000 * GIB),
    );
    let (roster, notices, task, _) = publishing(&world);
    roster.view(&ada(), SESSION).await.expect("first view");

    // When — someone stops it in Coder's own UI; the next poll sees it
    world.lifecycles.set(DEVBOX, HostPower::Stopped, None);
    world.clock.advance_secs(30);
    roster.refresh_due(&ada(), SESSION).await.expect("polled");
    let texts = texts_eventually(&notices, 1).await;

    // Then
    assert_eq!(texts, vec!["host devbox (coder) stopped".to_string()]);
    task.abort();
}
