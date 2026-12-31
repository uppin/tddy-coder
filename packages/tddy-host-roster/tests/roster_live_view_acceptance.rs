//! A roster entry's live view: lifecycle state and scheduled shutdown, the running lifecycle task,
//! free disk (with its age), reachability, the refresh cadences, and the updates a change publishes.
//!
//! Fake lifecycles and disks, an in-memory task registry, a manual clock: no sleeps.
//!
//! Feature: docs/ft/daemon/1-WIP/PRD-2026-12-04-host-roster-host-roster.md

mod support;

use std::time::Duration;

use async_trait::async_trait;
use pretty_assertions::assert_eq;
use support::*;
use tddy_host_roster_api::api::roster_values::{
    DiskReading, HostDisk, Reachability, RosterHostKind, RunningTaskRef,
};
use tddy_host_service_api::api::host_lifecycle::{HostPower, HOST_START_TASK_KIND};
use tddy_task_api::api::{
    Retention, TaskBody, TaskContext, TaskLabels, TaskSpec, TaskStatus, Tasks, LABEL_HOST,
};

const DEADLINE: u64 = T0 + 2 * 60 * 60 * 1000;

/// A start task that runs until cancelled.
struct StillStarting;

#[async_trait]
impl TaskBody for StillStarting {
    async fn run(self: Box<Self>, ctx: TaskContext) -> TaskStatus {
        ctx.cancel_token().cancelled().await;
        TaskStatus::Cancelled
    }
}

fn the_devbox_world(lifecycles: TheLifecycles, disks: TheDisks) -> ARoster {
    a_roster_world(
        TheSessions::default().with(
            SESSION,
            vec![an_auto_host(DEVBOX, RosterHostKind::Coder, "child-a")],
        ),
        TheDirectory::default(),
        lifecycles,
        disks,
    )
}

#[tokio::test]
async fn an_entry_carries_its_hosts_lifecycle_state_and_scheduled_shutdown() {
    // Given
    let world = the_devbox_world(
        TheLifecycles::default().with(DEVBOX, HostPower::Running, Some(DEADLINE)),
        TheDisks::default().with(DEVBOX, 400 * GIB, 1000 * GIB),
    );

    // When
    let view = world
        .roster()
        .view(&ada(), SESSION)
        .await
        .expect("the view is built");

    // Then
    let lifecycle = view[0].lifecycle.as_ref().expect("a lifecycle state");
    assert_eq!(
        (lifecycle.power.clone(), lifecycle.shutdown_at_unix_ms),
        (HostPower::Running, Some(DEADLINE))
    );
    assert_eq!(view[0].reachability, Reachability::Reachable);
}

#[tokio::test]
async fn an_entry_carries_the_running_lifecycle_task_of_its_host() {
    // Given — a start task for the devbox is running
    let world = the_devbox_world(
        TheLifecycles::default().with(DEVBOX, HostPower::Starting, None),
        TheDisks::default().with(DEVBOX, 400 * GIB, 1000 * GIB),
    );
    let mut labels = TaskLabels::default();
    labels.0.insert(LABEL_HOST.to_string(), DEVBOX.to_string());
    let task = world
        .tasks
        .spawn_with(
            Box::new(StillStarting),
            TaskSpec {
                kind: HOST_START_TASK_KIND.to_string(),
                session_id: SESSION.to_string(),
                labels,
                retention: Retention::Kept,
                with_log: true,
                ..Default::default()
            },
        )
        .await;

    // When
    let view = world
        .roster()
        .view(&ada(), SESSION)
        .await
        .expect("the view is built");

    // Then
    assert_eq!(
        view[0].running_task,
        Some(RunningTaskRef {
            task_id: task.id.0.clone(),
            daemon_instance_id: LAPTOP.to_string(),
            kind: HOST_START_TASK_KIND.to_string(),
        })
    );
    world.tasks.cancel_task(&task.id).await;
}

#[tokio::test]
async fn a_running_coder_host_shows_its_free_disk_measured_through_the_disk_probe() {
    // Given — 12 GiB free of 100 GiB: below the 25 GiB threshold
    let world = the_devbox_world(
        TheLifecycles::default().with(DEVBOX, HostPower::Running, None),
        TheDisks::default().with(DEVBOX, 12 * GIB, 100 * GIB),
    );

    // When
    let view = world
        .roster()
        .view(&ada(), SESSION)
        .await
        .expect("the view is built");

    // Then
    assert_eq!(
        view[0].disk,
        DiskReading::Measured(HostDisk {
            free_bytes: 12 * GIB,
            total_bytes: 100 * GIB,
            low: true,
            observed_unix_ms: T0
        })
    );
}

#[tokio::test]
async fn a_failed_disk_probe_marks_the_host_unreachable_with_the_reason() {
    // Given
    let world = the_devbox_world(
        TheLifecycles::default().with(DEVBOX, HostPower::Running, None),
        TheDisks::default().failing(DEVBOX, "did not answer within 15 s"),
    );

    // When
    let view = world
        .roster()
        .view(&ada(), SESSION)
        .await
        .expect("the view is built");

    // Then
    assert_eq!(
        view[0].reachability,
        Reachability::Unreachable("did not answer within 15 s".to_string())
    );
}

#[tokio::test]
async fn a_daemon_host_lists_as_reachable_with_its_free_disk() {
    // Given — a daemon host on the roster whose disk can be measured
    let world = a_roster_world(
        TheSessions::default().with(
            SESSION,
            vec![an_auto_host(LAPTOP, RosterHostKind::Daemon, "child-a")],
        ),
        TheDirectory::default(),
        TheLifecycles::default(),
        TheDisks::default().with(LAPTOP, 412 * GIB, 1024 * GIB),
    );

    // When
    let view = world
        .roster()
        .view(&ada(), SESSION)
        .await
        .expect("the view is built");

    // Then — reachable, with the disk reading
    assert_eq!(view[0].reachability, Reachability::Reachable);
    assert_eq!(
        view[0].disk,
        DiskReading::Measured(HostDisk {
            free_bytes: 412 * GIB,
            total_bytes: 1024 * GIB,
            low: false,
            observed_unix_ms: T0,
        })
    );
}

#[tokio::test]
async fn a_peer_daemon_that_cannot_report_disk_stays_reachable_asking_for_a_newer_daemon() {
    // Given — a daemon host whose disk probe answers that its build predates the disk method
    let world = a_roster_world(
        TheSessions::default().with(
            SESSION,
            vec![an_auto_host(LAPTOP, RosterHostKind::Daemon, "child-a")],
        ),
        TheDirectory::default(),
        TheLifecycles::default(),
        TheDisks::default().of_an_older_daemon(LAPTOP),
    );

    // When
    let view = world
        .roster()
        .view(&ada(), SESSION)
        .await
        .expect("the view is built");

    // Then — the daemon answers, so the host is reachable; its disk reads as needing a newer
    // daemon, never as an unreachable host.
    assert_eq!(view[0].reachability, Reachability::Reachable);
    assert_eq!(view[0].disk, DiskReading::NeedsNewerDaemon);
}

#[tokio::test]
async fn a_stopped_host_keeps_its_last_disk_value_and_its_age() {
    // Given — measured while running
    let world = the_devbox_world(
        TheLifecycles::default().with(DEVBOX, HostPower::Running, None),
        TheDisks::default().with(DEVBOX, 400 * GIB, 1000 * GIB),
    );
    let roster = world.roster();
    roster.view(&ada(), SESSION).await.expect("first view");

    // When — it stops, and an hour passes
    world.lifecycles.set(DEVBOX, HostPower::Stopped, None);
    world.clock.advance_secs(60 * 60);
    let view = roster
        .refresh_now(&ada(), SESSION)
        .await
        .expect("refreshed");

    // Then — the last value, with when it was measured
    assert_eq!(
        view[0].lifecycle.as_ref().map(|l| l.power.clone()),
        Some(HostPower::Stopped)
    );
    assert_eq!(
        view[0].disk,
        DiskReading::Measured(HostDisk {
            free_bytes: 400 * GIB,
            total_bytes: 1000 * GIB,
            low: false,
            observed_unix_ms: T0,
        })
    );
}

#[tokio::test]
async fn the_poller_cadence_is_thirty_seconds_and_five_while_a_lifecycle_task_runs() {
    // Given — one read at T0
    let world = the_devbox_world(
        TheLifecycles::default().with(DEVBOX, HostPower::Running, None),
        TheDisks::default().with(DEVBOX, 400 * GIB, 1000 * GIB),
    );
    let roster = world.roster();
    roster
        .refresh_due(&ada(), SESSION)
        .await
        .expect("first pass");
    assert_eq!(world.lifecycles.reads_of(DEVBOX), 1);

    // When / Then — 10 s later nothing is due; at 30 s it is
    world.clock.advance_secs(10);
    roster
        .refresh_due(&ada(), SESSION)
        .await
        .expect("pass at 10 s");
    assert_eq!(world.lifecycles.reads_of(DEVBOX), 1, "not due at 10 s");
    world.clock.advance_secs(20);
    roster
        .refresh_due(&ada(), SESSION)
        .await
        .expect("pass at 30 s");
    assert_eq!(world.lifecycles.reads_of(DEVBOX), 2, "due at 30 s");

    // When — a lifecycle task starts; 5 s later it is due again
    let mut labels = TaskLabels::default();
    labels.0.insert(LABEL_HOST.to_string(), DEVBOX.to_string());
    let task = world
        .tasks
        .spawn_with(
            Box::new(StillStarting),
            TaskSpec {
                kind: HOST_START_TASK_KIND.to_string(),
                labels,
                with_log: true,
                ..Default::default()
            },
        )
        .await;
    world.clock.advance_secs(5);
    roster
        .refresh_due(&ada(), SESSION)
        .await
        .expect("pass 5 s into the task");

    // Then
    assert_eq!(
        world.lifecycles.reads_of(DEVBOX),
        3,
        "due every 5 s while a lifecycle task runs"
    );
    world.tasks.cancel_task(&task.id).await;
}

#[tokio::test]
async fn a_roster_update_carries_the_previous_and_current_views() {
    // Given
    let world = the_devbox_world(
        TheLifecycles::default().with(DEVBOX, HostPower::Running, Some(DEADLINE)),
        TheDisks::default().with(DEVBOX, 400 * GIB, 1000 * GIB),
    );
    let roster = world.roster();
    roster.view(&ada(), SESSION).await.expect("first view");
    let mut updates = roster.subscribe();

    // When — the deadline moves an hour later
    world
        .lifecycles
        .set(DEVBOX, HostPower::Running, Some(DEADLINE + 60 * 60 * 1000));
    roster
        .refresh_now(&ada(), SESSION)
        .await
        .expect("refreshed");
    let update = tokio::time::timeout(Duration::from_secs(10), updates.recv())
        .await
        .expect("an update")
        .expect("the channel is open");

    // Then
    assert_eq!(update.session_id, SESSION);
    assert_eq!(
        update.previous[0]
            .lifecycle
            .as_ref()
            .and_then(|l| l.shutdown_at_unix_ms),
        Some(DEADLINE)
    );
    assert_eq!(
        update.current[0]
            .lifecycle
            .as_ref()
            .and_then(|l| l.shutdown_at_unix_ms),
        Some(DEADLINE + 60 * 60 * 1000)
    );
    assert_eq!(update.manual_add, None);
}
