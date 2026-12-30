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
use tddy_service_interface::proto::host::{
    GetHostDiskRequest, GetHostLaunchScriptExampleRequest, GetHostLaunchScriptsRequest,
    HostLaunchScript, HostRosterEvent, HostService, InstallHostLaunchScriptsRequest,
    ListHostRosterRequest, ProbeHostLaunchScriptsRequest, PutHostLaunchScriptRequest, RosterHost,
    RosterHostKindProto, WatchHostRosterRequest,
};
use tddy_worktree_service_api::api::filesystem_space::{FilesystemSpace, FilesystemSpaceProbe};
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

    async fn put_launch_script(
        &self,
        caller: &RosterCaller,
        session_id: &str,
        _host_id: &str,
        name: &str,
        body: &str,
    ) -> Result<HostLaunchScript, Status> {
        self.asked
            .lock()
            .unwrap()
            .push((caller.clone(), session_id.to_string()));
        Ok(HostLaunchScript {
            name: name.to_string(),
            body: body.to_string(),
            sha256: "fake".to_string(),
            updated_unix_ms: 1,
            installed_sha256: String::new(),
        })
    }

    async fn get_launch_scripts(
        &self,
        _caller: &RosterCaller,
        _session_id: &str,
        _host_id: &str,
    ) -> Result<Vec<HostLaunchScript>, Status> {
        Ok(vec![])
    }

    async fn launch_script_example(
        &self,
        _caller: &RosterCaller,
        _session_id: &str,
        _host_id: &str,
    ) -> Result<(String, RosterHostKindProto), Status> {
        Ok((
            "#!/bin/bash\n".to_string(),
            RosterHostKindProto::RosterHostKindSsh,
        ))
    }

    async fn install_launch_scripts(
        &self,
        caller: &RosterCaller,
        session_id: &str,
        host_id: &str,
    ) -> Result<(Vec<HostLaunchScript>, String), Status> {
        self.asked
            .lock()
            .unwrap()
            .push((caller.clone(), session_id.to_string()));
        Ok((
            vec![HostLaunchScript {
                name: "tddy-start-session".to_string(),
                body: "#!/bin/bash".to_string(),
                sha256: "fake".to_string(),
                updated_unix_ms: 1,
                installed_sha256: "fake".to_string(),
            }],
            format!("probe ok on {host_id}"),
        ))
    }

    async fn probe_launch_scripts(
        &self,
        caller: &RosterCaller,
        session_id: &str,
        _host_id: &str,
    ) -> Result<String, Status> {
        self.asked
            .lock()
            .unwrap()
            .push((caller.clone(), session_id.to_string()));
        Ok("probe ok".to_string())
    }

    async fn put_worktree_launch_script(
        &self,
        caller: &RosterCaller,
        session_id: &str,
        _host_id: &str,
        repo: &str,
        name: &str,
        body: &str,
    ) -> Result<(HostLaunchScript, String), Status> {
        self.asked
            .lock()
            .unwrap()
            .push((caller.clone(), session_id.to_string()));
        Ok((
            HostLaunchScript {
                name: name.to_string(),
                body: body.to_string(),
                sha256: "fake".to_string(),
                updated_unix_ms: 1,
                installed_sha256: String::new(),
            },
            repo.to_string(),
        ))
    }

    async fn get_worktree_launch_scripts(
        &self,
        caller: &RosterCaller,
        session_id: &str,
        _host_id: &str,
        repo: &str,
    ) -> Result<(Vec<HostLaunchScript>, String), Status> {
        self.asked
            .lock()
            .unwrap()
            .push((caller.clone(), session_id.to_string()));
        Ok((vec![], repo.to_string()))
    }
}

#[tokio::test]
async fn list_host_roster_asks_the_port_with_the_callers_subject_and_os_user() {
    // Given
    let data = tempfile::tempdir().expect("tempdir");
    let port = Arc::new(ARecordingRoster::default());
    let service =
        test_service(data.path(), tddy_fs_testing::disk_fs()).with_host_roster(port.clone());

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
    let service =
        test_service(data.path(), tddy_fs_testing::disk_fs()).with_host_roster(port.clone());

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
    let service = test_service(data.path(), tddy_fs_testing::disk_fs())
        .with_host_roster(Arc::new(ARecordingRoster::default()));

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
async fn put_host_launch_script_asks_the_port_and_answers_the_script() {
    // Given
    let data = tempfile::tempdir().expect("tempdir");
    let port = Arc::new(ARecordingRoster::default());
    let service =
        test_service(data.path(), tddy_fs_testing::disk_fs()).with_host_roster(port.clone());

    // When
    let script = service
        .put_host_launch_script(Request::direct(PutHostLaunchScriptRequest {
            session_token: TEST_TOKEN.to_string(),
            session_id: SESSION.to_string(),
            host_id: "laptop".to_string(),
            name: "tddy-start-session".to_string(),
            body: "#!/bin/bash".to_string(),
            daemon_instance_id: String::new(),
        }))
        .await
        .expect("the script is put")
        .into_inner()
        .script
        .expect("a script");

    // Then the port's answer comes back, and the port saw the caller's subject
    assert_eq!(script.name, "tddy-start-session");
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
async fn get_host_launch_scripts_answers_what_the_port_holds() {
    // Given
    let data = tempfile::tempdir().expect("tempdir");
    let service = test_service(data.path(), tddy_fs_testing::disk_fs())
        .with_host_roster(Arc::new(ARecordingRoster::default()));

    // When
    let scripts = service
        .get_host_launch_scripts(Request::direct(GetHostLaunchScriptsRequest {
            session_token: TEST_TOKEN.to_string(),
            session_id: SESSION.to_string(),
            host_id: "laptop".to_string(),
            daemon_instance_id: String::new(),
        }))
        .await
        .expect("the scripts are read")
        .into_inner()
        .scripts;

    // Then the recording port holds none
    assert!(scripts.is_empty());
}

#[tokio::test]
async fn get_host_launch_script_example_answers_the_ports_example() {
    // Given
    let data = tempfile::tempdir().expect("tempdir");
    let service = test_service(data.path(), tddy_fs_testing::disk_fs())
        .with_host_roster(Arc::new(ARecordingRoster::default()));

    // When
    let example = service
        .get_host_launch_script_example(Request::direct(GetHostLaunchScriptExampleRequest {
            session_token: TEST_TOKEN.to_string(),
            session_id: SESSION.to_string(),
            host_id: "laptop".to_string(),
            daemon_instance_id: String::new(),
        }))
        .await
        .expect("the example is read")
        .into_inner();

    // Then the SSH example comes back with its kind
    assert_eq!(example.body, "#!/bin/bash\n");
    assert_eq!(example.kind, RosterHostKindProto::RosterHostKindSsh as i32);
}

#[tokio::test]
async fn install_host_launch_scripts_asks_the_port_and_answers_its_outcome() {
    // Given
    let data = tempfile::tempdir().expect("tempdir");
    let port = Arc::new(ARecordingRoster::default());
    let service =
        test_service(data.path(), tddy_fs_testing::disk_fs()).with_host_roster(port.clone());

    // When
    let outcome = service
        .install_host_launch_scripts(Request::direct(InstallHostLaunchScriptsRequest {
            session_token: TEST_TOKEN.to_string(),
            session_id: SESSION.to_string(),
            host_id: "laptop/ssh/build-box".to_string(),
            daemon_instance_id: String::new(),
        }))
        .await
        .expect("the install runs")
        .into_inner();

    // Then the port's answer comes back, and the port saw the caller's subject
    assert_eq!(outcome.probe_output, "probe ok on laptop/ssh/build-box");
    assert_eq!(outcome.installed.len(), 1);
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
async fn probe_host_launch_scripts_asks_the_port_and_answers_its_output() {
    // Given
    let data = tempfile::tempdir().expect("tempdir");
    let port = Arc::new(ARecordingRoster::default());
    let service =
        test_service(data.path(), tddy_fs_testing::disk_fs()).with_host_roster(port.clone());

    // When
    let outcome = service
        .probe_host_launch_scripts(Request::direct(ProbeHostLaunchScriptsRequest {
            session_token: TEST_TOKEN.to_string(),
            session_id: SESSION.to_string(),
            host_id: "laptop".to_string(),
            daemon_instance_id: String::new(),
        }))
        .await
        .expect("the probe runs")
        .into_inner();

    // Then the port's output comes back, and the port saw the caller's subject
    assert_eq!(outcome.probe_output, "probe ok");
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
async fn a_daemon_with_no_host_roster_refuses_the_launch_script_rpcs() {
    // Given a service with no roster attached
    let data = tempfile::tempdir().expect("tempdir");
    let service = test_service(data.path(), tddy_fs_testing::disk_fs());

    // When a launch script is put
    let refused = service
        .put_host_launch_script(Request::direct(PutHostLaunchScriptRequest {
            session_token: TEST_TOKEN.to_string(),
            session_id: SESSION.to_string(),
            host_id: "laptop".to_string(),
            name: "tddy-start-session".to_string(),
            body: "x".to_string(),
            daemon_instance_id: String::new(),
        }))
        .await
        .expect_err("no roster");

    // Then it is refused, saying the daemon keeps no rosters
    assert_eq!(refused.code, tddy_rpc::Code::FailedPrecondition);
    assert!(refused.message.contains("keeps no"), "{}", refused.message);

    // And the install and probe are refused the same way
    let install = service
        .install_host_launch_scripts(Request::direct(InstallHostLaunchScriptsRequest {
            session_token: TEST_TOKEN.to_string(),
            session_id: SESSION.to_string(),
            host_id: "laptop".to_string(),
            daemon_instance_id: String::new(),
        }))
        .await
        .expect_err("no roster");
    assert_eq!(install.code, tddy_rpc::Code::FailedPrecondition);
    let probe = service
        .probe_host_launch_scripts(Request::direct(ProbeHostLaunchScriptsRequest {
            session_token: TEST_TOKEN.to_string(),
            session_id: SESSION.to_string(),
            host_id: "laptop".to_string(),
            daemon_instance_id: String::new(),
        }))
        .await
        .expect_err("no roster");
    assert_eq!(probe.code, tddy_rpc::Code::FailedPrecondition);
}

#[tokio::test]
async fn get_host_disk_is_refused_when_no_filesystem_probe_is_wired() {
    // Given
    let data = tempfile::tempdir().expect("tempdir");
    let service = test_service(data.path(), tddy_fs_testing::disk_fs());

    // When
    let refused = service
        .get_host_disk(Request::direct(GetHostDiskRequest {
            session_token: TEST_TOKEN.to_string(),
            daemon_instance_id: String::new(),
        }))
        .await
        .expect_err("no filesystem probe");

    // Then
    assert_eq!(refused.code, tddy_rpc::Code::FailedPrecondition);
}

/// A probe of a filesystem that is half full.
struct AHalfFullDisk;

impl FilesystemSpaceProbe for AHalfFullDisk {
    fn local_filesystem_space(&self, _path: &std::path::Path) -> Option<FilesystemSpace> {
        Some(FilesystemSpace {
            free_bytes: 512,
            total_bytes: 1024,
        })
    }
}

#[tokio::test]
async fn get_host_disk_answers_this_daemons_free_and_total_disk() {
    // Given
    let data = tempfile::tempdir().expect("tempdir");
    let service = test_service(data.path(), tddy_fs_testing::disk_fs())
        .with_filesystem_space(Arc::new(AHalfFullDisk));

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
