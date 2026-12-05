//! The roster RPCs on `HostService` are served through its `HostRosterPort` with the caller's
//! subject and OS user; `WatchHostRoster` streams what the port sends; `GetHostDisk` answers this
//! daemon's free disk.
//!
//! The port is a recording fake; the roster itself is `tddy-host-roster`'s to test.
//!
//! Feature: docs/ft/daemon/1-WIP/PRD-2026-12-04-host-roster-host-roster.md

use std::sync::{Arc, Mutex};
use std::time::Duration;

use async_trait::async_trait;
use pretty_assertions::assert_eq;
use tddy_host_service::host_roster_port::{HostRosterPort, RosterCaller};
use tddy_host_service::test_util::{test_service, TEST_TOKEN, TEST_USER};
use tddy_rpc::{Request, Status};
use tddy_service::proto::host::{
    GetHostDiskRequest, HostRosterEvent, HostService, ListHostRosterRequest, RosterHost,
    WatchHostRosterRequest,
};
use tokio::sync::mpsc;
use tokio_stream::StreamExt;

const SESSION: &str = "orchestrator-1";

fn a_host(host_id: &str) -> RosterHost {
    RosterHost {
        host_id: host_id.to_string(),
        label: host_id.to_string(),
        reachable: true,
        ..Default::default()
    }
}

/// Answers a fixed roster, records who asked, and hands out the watch's sender to the test.
#[derive(Default)]
struct ARecordingRoster {
    asked: Mutex<Vec<(RosterCaller, String)>>,
    watch_sender: Mutex<Option<mpsc::Sender<Result<HostRosterEvent, Status>>>>,
}

#[async_trait]
impl HostRosterPort for ARecordingRoster {
    async fn list(
        &self,
        caller: &RosterCaller,
        session_id: &str,
    ) -> Result<Vec<RosterHost>, Status> {
        self.asked
            .lock()
            .unwrap()
            .push((caller.clone(), session_id.to_string()));
        Ok(vec![a_host("laptop")])
    }

    async fn watch(
        &self,
        caller: &RosterCaller,
        session_id: &str,
    ) -> Result<mpsc::Receiver<Result<HostRosterEvent, Status>>, Status> {
        self.asked
            .lock()
            .unwrap()
            .push((caller.clone(), session_id.to_string()));
        let (tx, rx) = mpsc::channel(8);
        tx.send(Ok(HostRosterEvent {
            hosts: vec![a_host("laptop")],
        }))
        .await
        .expect("snapshot");
        *self.watch_sender.lock().unwrap() = Some(tx);
        Ok(rx)
    }

    async fn add(
        &self,
        _caller: &RosterCaller,
        _session_id: &str,
        host_id: &str,
    ) -> Result<RosterHost, Status> {
        Ok(a_host(host_id))
    }

    async fn remove(
        &self,
        _caller: &RosterCaller,
        _session_id: &str,
        _host_id: &str,
    ) -> Result<bool, Status> {
        Ok(true)
    }
}

#[tokio::test]
async fn list_host_roster_asks_the_port_with_the_callers_subject_and_os_user() {
    // Given
    let data = tempfile::tempdir().expect("tempdir");
    let port = Arc::new(ARecordingRoster::default());
    let service = test_service(data.path()).with_host_roster(port.clone());

    // When
    let hosts = service
        .list_host_roster(Request::direct(ListHostRosterRequest {
            session_token: TEST_TOKEN.to_string(),
            session_id: SESSION.to_string(),
            daemon_instance_id: String::new(),
        }))
        .await
        .expect("the roster is listed")
        .into_inner()
        .hosts;

    // Then
    assert_eq!(hosts, vec![a_host("laptop")]);
    assert_eq!(
        port.asked.lock().unwrap().clone(),
        vec![(
            RosterCaller {
                subject: TEST_USER.to_string(),
                os_user: "testdev".to_string()
            },
            SESSION.to_string()
        )]
    );
}

#[tokio::test]
async fn watch_host_roster_sends_the_snapshot_then_each_change() {
    // Given
    let data = tempfile::tempdir().expect("tempdir");
    let port = Arc::new(ARecordingRoster::default());
    let service = test_service(data.path()).with_host_roster(port.clone());

    // When
    let mut stream = service
        .watch_host_roster(Request::direct(WatchHostRosterRequest {
            session_token: TEST_TOKEN.to_string(),
            session_id: SESSION.to_string(),
            daemon_instance_id: String::new(),
        }))
        .await
        .expect("the watch opens")
        .into_inner();
    let snapshot = tokio::time::timeout(Duration::from_secs(10), stream.next())
        .await
        .expect("a snapshot")
        .expect("open")
        .expect("ok");
    let sender = port
        .watch_sender
        .lock()
        .unwrap()
        .clone()
        .expect("the port was watched");
    sender
        .send(Ok(HostRosterEvent {
            hosts: vec![a_host("laptop"), a_host("laptop/ssh/build-box")],
        }))
        .await
        .expect("a change");
    let change = tokio::time::timeout(Duration::from_secs(10), stream.next())
        .await
        .expect("a change")
        .expect("open")
        .expect("ok");

    // Then
    assert_eq!(snapshot.hosts, vec![a_host("laptop")]);
    assert_eq!(change.hosts.len(), 2);
}

#[tokio::test]
async fn an_unknown_token_cannot_read_a_roster() {
    // Given
    let data = tempfile::tempdir().expect("tempdir");
    let service = test_service(data.path()).with_host_roster(Arc::new(ARecordingRoster::default()));

    // When
    let refused = service
        .list_host_roster(Request::direct(ListHostRosterRequest {
            session_token: "not-a-token".to_string(),
            session_id: SESSION.to_string(),
            daemon_instance_id: String::new(),
        }))
        .await
        .expect_err("unauthenticated");

    // Then
    assert_eq!(refused.code, tddy_rpc::Code::Unauthenticated);
}

#[tokio::test]
async fn get_host_disk_answers_this_daemons_free_and_total_disk() {
    // Given
    let data = tempfile::tempdir().expect("tempdir");
    let service = test_service(data.path());

    // When
    let disk = service
        .get_host_disk(Request::direct(GetHostDiskRequest {
            session_token: TEST_TOKEN.to_string(),
            daemon_instance_id: String::new(),
        }))
        .await
        .expect("the disk is measured")
        .into_inner()
        .disk
        .expect("a disk");

    // Then
    assert!(disk.total_bytes > 0, "a filesystem with a size");
    assert!(disk.free_bytes <= disk.total_bytes);
    assert!(disk.observed_unix_ms > 0);
}
