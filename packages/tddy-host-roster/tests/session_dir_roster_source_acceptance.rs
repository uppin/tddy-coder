//! Automatic entries read from a real sessions dir (a tempdir written with `tddy-changeset`'s own
//! writers): the session's own host, its children (`orchestrator_session_id`) on a Coder target or
//! split across an agent and a codebase daemon, and a work item linked to a session on another daemon.
//!
//! Feature: docs/ft/daemon/1-WIP/PRD-2026-12-04-host-roster-host-roster.md

use std::path::{Path, PathBuf};

use pretty_assertions::assert_eq;
use tddy_changeset_api::api::changeset::LinkedSession;
use tddy_changeset_api::api::changeset::{Changeset, WorkItem};
use tddy_changeset_api::api::session_lifecycle::unified_session_dir_path;
use tddy_changeset_api::api::session_metadata::{write_session_metadata_on, SessionMetadata};
use tddy_changeset_api::api::session_target::SessionTarget;
use tddy_changeset_api::api::session_work_queue::SessionWorkQueues;
use tddy_changeset_api::api::store::write_changeset_on;
use tddy_fs_testing::Fs;
use tddy_host_roster::{AutoHost, RosterSessionSource, SessionDirRosterSource};
use tddy_host_roster_api::api::roster_values::RosterHostKind;

const LAPTOP: &str = "laptop";
const ORCHESTRATOR: &str = "orchestrator-1";
const WORK: &str = "coder-3f1c9a52@coder.example.com";

/// A session in `base`, with the metadata `shape` gives it and, when `orchestrator` is named, a
/// changeset naming it as the session's orchestrator.
fn a_session(
    base: &Path,
    id: &str,
    orchestrator: Option<&str>,
    shape: impl FnOnce(&mut SessionMetadata),
) -> PathBuf {
    a_session_on(&tddy_fs_testing::DiskFs, base, id, orchestrator, shape)
}

/// [`a_session`] held by `fs`.
fn a_session_on(
    fs: &dyn Fs,
    base: &Path,
    id: &str,
    orchestrator: Option<&str>,
    shape: impl FnOnce(&mut SessionMetadata),
) -> PathBuf {
    let dir = unified_session_dir_path(base, id);
    fs.create_dir_all(&dir).expect("the session dir");
    let mut metadata: SessionMetadata = serde_yaml::from_str(&format!(
        "session_id: {id}\nproject_id: tddy-coder\ncreated_at: 2026-12-04T10:00:00Z\nupdated_at: 2026-12-04T10:00:00Z\nstatus: active\n"
    ))
    .expect("minimal session metadata");
    shape(&mut metadata);
    write_session_metadata_on(fs, &dir, &metadata).expect("write .session.yaml");
    if let Some(orchestrator) = orchestrator {
        write_changeset_on(
            fs,
            &dir,
            &Changeset {
                orchestrator_session_id: Some(orchestrator.to_string()),
                ..Default::default()
            },
        )
        .expect("write changeset.yaml");
    }
    dir
}

fn hosts_by_session(hosts: &[AutoHost]) -> Vec<(String, String, RosterHostKind)> {
    let mut seen: Vec<(String, String, RosterHostKind)> = hosts
        .iter()
        .map(|h| (h.via_session.clone(), h.host_id.clone(), h.kind))
        .collect();
    seen.sort();
    seen
}

#[tokio::test]
async fn the_session_contributes_its_own_host() {
    // Given
    let base = tempfile::tempdir().expect("tempdir");
    a_session(base.path(), ORCHESTRATOR, None, |_| {});

    // When
    let hosts = SessionDirRosterSource::new(tddy_fs_testing::disk_fs(), LAPTOP)
        .auto_hosts(base.path(), ORCHESTRATOR)
        .await
        .expect("the hosts are read");

    // Then
    assert_eq!(
        hosts_by_session(&hosts),
        vec![(
            ORCHESTRATOR.to_string(),
            LAPTOP.to_string(),
            RosterHostKind::Daemon
        )]
    );
}

#[tokio::test]
async fn a_coder_target_child_session_contributes_its_coder_workspace_host() {
    // Given — a child of the orchestrator runs on ada's devbox
    let base = tempfile::tempdir().expect("tempdir");
    a_session(base.path(), ORCHESTRATOR, None, |_| {});
    a_session(base.path(), "child-a", Some(ORCHESTRATOR), |m| {
        m.target = Some(SessionTarget::Coder {
            account_id: WORK.to_string(),
            owner: "ada".to_string(),
            workspace: "devbox".to_string(),
            agent: None,
            forward_agent: false,
        });
    });
    a_session(
        base.path(),
        "someone-elses",
        Some("another-orchestrator"),
        |_| {},
    );

    // When
    let hosts = SessionDirRosterSource::new(tddy_fs_testing::disk_fs(), LAPTOP)
        .auto_hosts(base.path(), ORCHESTRATOR)
        .await
        .expect("the hosts are read");

    // Then
    assert_eq!(
        hosts_by_session(&hosts),
        vec![
            (
                "child-a".to_string(),
                format!("{LAPTOP}/coder/{WORK}/ada/devbox"),
                RosterHostKind::Coder
            ),
            (
                ORCHESTRATOR.to_string(),
                LAPTOP.to_string(),
                RosterHostKind::Daemon
            ),
        ]
    );
}

#[tokio::test]
async fn a_split_child_contributes_both_its_agent_host_and_its_codebase_host() {
    // Given — a split child: agent on workstation-b, codebase on the laptop's peer gpu-box
    let base = tempfile::tempdir().expect("tempdir");
    a_session(base.path(), ORCHESTRATOR, None, |_| {});
    a_session(base.path(), "split-child", Some(ORCHESTRATOR), |m| {
        m.agent_daemon_instance_id = Some("workstation-b".to_string());
        m.codebase_daemon_instance_id = Some("gpu-box".to_string());
    });

    // When
    let hosts = SessionDirRosterSource::new(tddy_fs_testing::disk_fs(), LAPTOP)
        .auto_hosts(base.path(), ORCHESTRATOR)
        .await
        .expect("the hosts are read");

    // Then
    assert_eq!(
        hosts_by_session(&hosts),
        vec![
            (
                ORCHESTRATOR.to_string(),
                LAPTOP.to_string(),
                RosterHostKind::Daemon
            ),
            (
                "split-child".to_string(),
                "gpu-box".to_string(),
                RosterHostKind::Daemon
            ),
            (
                "split-child".to_string(),
                "workstation-b".to_string(),
                RosterHostKind::Daemon
            ),
        ]
    );
}

#[tokio::test]
async fn a_queue_item_linked_to_a_session_on_another_daemon_contributes_that_daemon() {
    // Given — the orchestrator's work item is linked to a session held by workstation-b
    let base = tempfile::tempdir().expect("tempdir");
    a_session(base.path(), ORCHESTRATOR, None, |_| {});
    let queues = SessionWorkQueues::with_fs(
        base.path().join("sessions"),
        std::sync::Arc::new(tddy_fs_testing::DiskFs),
    );
    queues
        .create_for_session(ORCHESTRATOR, "tddy-coder", 1_796_400_000_000)
        .expect("the queue is created");
    queues
        .update(ORCHESTRATOR, |queue| {
            queue.nodes.push(WorkItem {
                node_id: "n1".to_string(),
                linked_sessions: vec![LinkedSession {
                    session_id: "remote-worker".to_string(),
                    daemon_instance_id: "workstation-b".to_string(),
                }],
                ..Default::default()
            })
        })
        .expect("the item is added");

    // When
    let hosts = SessionDirRosterSource::new(tddy_fs_testing::disk_fs(), LAPTOP)
        .auto_hosts(base.path(), ORCHESTRATOR)
        .await
        .expect("the hosts are read");

    // Then
    assert_eq!(
        hosts_by_session(&hosts),
        vec![
            (
                ORCHESTRATOR.to_string(),
                LAPTOP.to_string(),
                RosterHostKind::Daemon
            ),
            (
                "remote-worker".to_string(),
                "workstation-b".to_string(),
                RosterHostKind::Daemon
            ),
        ]
    );
}

#[tokio::test]
async fn sessions_held_only_by_the_filesystem_port_contribute_their_hosts() {
    // Given — an orchestrator, a split child of it and a work item's session, none on the real disk
    let fs = tddy_fs_testing::mem_fs();
    let base = Path::new("/in-memory/tddy-home");
    a_session_on(&*fs, base, ORCHESTRATOR, None, |_| {});
    a_session_on(&*fs, base, "split-child", Some(ORCHESTRATOR), |m| {
        m.agent_daemon_instance_id = Some("workstation-b".to_string());
    });
    a_session_on(&*fs, base, "queued-worker", None, |m| {
        m.agent_daemon_instance_id = Some("gpu-box".to_string());
    });
    let queues = SessionWorkQueues::with_fs(base.join("sessions"), fs.clone());
    queues
        .create_for_session(ORCHESTRATOR, "tddy-coder", 1_796_400_000_000)
        .expect("the queue is created");
    queues
        .update(ORCHESTRATOR, |queue| {
            queue.nodes.push(WorkItem {
                node_id: "n1".to_string(),
                session_id: Some("queued-worker".to_string()),
                ..Default::default()
            })
        })
        .expect("the item is added");

    // When
    let hosts = SessionDirRosterSource::new(fs, LAPTOP)
        .auto_hosts(base, ORCHESTRATOR)
        .await
        .expect("the hosts are read");

    // Then
    assert_eq!(
        hosts_by_session(&hosts),
        vec![
            (
                ORCHESTRATOR.to_string(),
                LAPTOP.to_string(),
                RosterHostKind::Daemon
            ),
            (
                "queued-worker".to_string(),
                "gpu-box".to_string(),
                RosterHostKind::Daemon
            ),
            (
                "split-child".to_string(),
                "workstation-b".to_string(),
                RosterHostKind::Daemon
            ),
        ]
    );
}
