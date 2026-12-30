//! `GetHostLifecycle`, `StartHost`, `StopHost` on `HostService`: served through the real
//! `HostLifecycles` resolver (a Coder kind over a fake deployment), refused with a reason for hosts
//! that have no lifecycle, and forwarded to the host's parent daemon when that is another daemon.
//!
//! The peer is an in-memory `PeerForwarder` behind a real `CommonRoom`; no LiveKit.
//!
//! Feature: docs/ft/daemon/1-WIP/PRD-2026-12-04-host-roster-coder-lifecycle.md

#![cfg(unix)]

use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use pretty_assertions::assert_eq;
use prost::Message;
use tddy_credentials_api::api::SecretString;
use tddy_daemon_extensions::PeerForwarder;
use tddy_daemon_kernel_api::api::peer_forwarding::CommonRoom;
use tddy_daemon_kernel_config::DaemonConfig;
use tddy_host_service::coder_lifecycle::CoderHostLifecycle;
use tddy_host_service::coder_rest::{CoderRestError, CoderWorkspaceApi, CoderWorkspaceDetail};
use tddy_host_service::coder_workspaces::CoderCredentials;
use tddy_host_service::host_lifecycle::{
    HostLifecycle, HostLifecycleError, HostLifecycleKind, HostLifecycles,
};
use tddy_host_service::multi_host::{DaemonInstanceId, EligibleDaemonInfo, EligibleDaemonSource};
use tddy_host_service::test_util::{test_config, test_user_resolver, TEST_TOKEN};
use tddy_host_service::HostServiceImpl;
use tddy_remote_shell_api::api::CoderWorkspaceRef;
use tddy_rpc::{Code, Request, Status};
use tddy_service_interface::proto::host::{
    GetHostLifecycleRequest, GetHostLifecycleResponse, HostLifecycleOpRequest, HostLifecycleState,
    HostPowerState, HostService,
};
use tddy_task_api::api::{LoggedProcess, LoggedProcesses, TaskBody, TaskContext, TaskStatus};
use tddy_task_contract::MemTasks;
use tokio::sync::mpsc;

const THIS_DAEMON: &str = "laptop";
const PEER: &str = "workstation-b";
const DEVBOX: &str = "laptop/coder/coder-3f1c9a52@coder.example.com/ada/devbox";
const DEADLINE: u64 = 1_796_409_000_000;

/// One running workspace with a deadline.
struct ARunningDevbox;

#[async_trait]
impl CoderWorkspaceApi for ARunningDevbox {
    async fn workspace(
        &self,
        _credentials: &CoderCredentials,
        _owner: &str,
        _name: &str,
    ) -> Result<CoderWorkspaceDetail, CoderRestError> {
        Ok(CoderWorkspaceDetail {
            id: "0f7e2b8c-1b7a-4b6e-9a11-3c2d1e0f9a88".to_string(),
            owner: "ada".to_string(),
            name: "devbox".to_string(),
            build_status: "running".to_string(),
            build_transition: "start".to_string(),
            deadline_unix_ms: Some(DEADLINE),
            max_deadline_unix_ms: None,
            ttl_ms: Some(8 * 60 * 60 * 1000),
        })
    }
}

/// `coder` runs that succeed as soon as their task starts: these scenarios assert which task a
/// lifecycle call started, never what the program printed.
struct ProgramsThatFinishAtOnce;

impl LoggedProcesses for ProgramsThatFinishAtOnce {
    fn body_of(&self, _process: LoggedProcess) -> Box<dyn TaskBody> {
        Box::new(AFinishedProgram)
    }
}

struct AFinishedProgram;

#[async_trait]
impl TaskBody for AFinishedProgram {
    async fn run(self: Box<Self>, _ctx: TaskContext) -> TaskStatus {
        TaskStatus::Completed { exit_code: Some(0) }
    }
}

/// The Coder kind for this test: every Coder id is the devbox.
struct TheDevboxKind {
    coder_cli: PathBuf,
}

#[async_trait]
impl HostLifecycleKind for TheDevboxKind {
    async fn resolve(
        &self,
        _subject: &str,
        host_id: &str,
    ) -> Result<Arc<dyn HostLifecycle>, HostLifecycleError> {
        Ok(Arc::new(CoderHostLifecycle::new(
            host_id,
            CoderWorkspaceRef {
                owner: "ada".to_string(),
                name: "devbox".to_string(),
                agent: None,
            },
            CoderCredentials::new(
                "https://coder.example.com",
                SecretString::new("session-token-ada".to_string()),
            ),
            Arc::new(ARunningDevbox),
            self.coder_cli.clone(),
            Arc::new(ProgramsThatFinishAtOnce),
            THIS_DAEMON,
        )))
    }
}

/// A peer that answers `GetHostLifecycle` with a stopped host and records what it was asked.
#[derive(Default)]
struct APeerHoldingTheHost {
    asked: Mutex<Vec<(String, String, GetHostLifecycleRequest)>>,
}

#[async_trait]
impl PeerForwarder for APeerHoldingTheHost {
    async fn is_connected(&self) -> bool {
        true
    }

    async fn call_unary(
        &self,
        peer_id: &str,
        service: &str,
        method: &str,
        body: Vec<u8>,
    ) -> Result<Vec<u8>, Status> {
        let request =
            GetHostLifecycleRequest::decode(body.as_slice()).expect("a lifecycle request");
        self.asked.lock().unwrap().push((
            peer_id.to_string(),
            format!("{service}/{method}"),
            request.clone(),
        ));
        Ok(GetHostLifecycleResponse {
            state: Some(HostLifecycleState {
                host_id: request.host_id,
                power: HostPowerState::HostPowerStopped as i32,
                ..Default::default()
            }),
        }
        .encode_to_vec())
    }

    async fn call_server_stream(
        &self,
        _peer_id: &str,
        _service: &str,
        method: &str,
        _body: Vec<u8>,
    ) -> Result<mpsc::Receiver<Result<Vec<u8>, Status>>, Status> {
        panic!("a lifecycle read opens no stream, but {method} was opened")
    }
}

/// The peer daemon is eligible.
struct ThePeerIsOnline;

#[async_trait]
impl EligibleDaemonSource for ThePeerIsOnline {
    fn list_eligible_daemons(&self) -> Vec<EligibleDaemonInfo> {
        vec![EligibleDaemonInfo {
            instance_id: DaemonInstanceId(PEER.to_string()),
            label: "workstation b".to_string(),
        }]
    }
}

fn this_daemons_config() -> DaemonConfig {
    DaemonConfig {
        daemon_instance_id: Some(THIS_DAEMON.to_string()),
        ..test_config()
    }
}

fn a_host_service(data: &tempfile::TempDir, bin: &tempfile::TempDir) -> HostServiceImpl {
    let coder_cli = bin.path().join("coder");
    std::fs::write(&coder_cli, "#!/bin/sh\necho \"coder $*\"\n").expect("write the stub");
    std::fs::set_permissions(&coder_cli, std::fs::Permissions::from_mode(0o755)).expect("chmod");
    HostServiceImpl::new(
        this_daemons_config(),
        data.path(),
        test_user_resolver(),
        tddy_fs_testing::disk_fs(),
    )
    .with_host_lifecycles(Arc::new(HostLifecycles::new(Arc::new(TheDevboxKind {
        coder_cli,
    }))))
    .with_tasks(std::sync::Arc::new(MemTasks::new()))
}

fn an_op_on(host_id: &str) -> Request<HostLifecycleOpRequest> {
    Request::direct(HostLifecycleOpRequest {
        session_token: TEST_TOKEN.to_string(),
        host_id: host_id.to_string(),
        requested_by_session_id: "orchestrator-1".to_string(),
    })
}

#[tokio::test]
async fn get_host_lifecycle_answers_the_coder_state_and_capabilities() {
    // Given
    let (data, bin) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let service = a_host_service(&data, &bin);

    // When
    let state = service
        .get_host_lifecycle(Request::direct(GetHostLifecycleRequest {
            session_token: TEST_TOKEN.to_string(),
            host_id: DEVBOX.to_string(),
        }))
        .await
        .expect("the lifecycle is read")
        .into_inner()
        .state
        .expect("a state");

    // Then
    assert_eq!(state.host_id, DEVBOX);
    assert_eq!(state.power, HostPowerState::HostPowerRunning as i32);
    assert_eq!(state.shutdown_at_unix_ms, Some(DEADLINE));
    let capabilities = state.capabilities.expect("capabilities");
    assert_eq!(
        (
            capabilities.start,
            capabilities.stop,
            capabilities.extend_shutdown
        ),
        // #host-roster 7/10 serves extending a Coder host's shutdown.
        (true, true, true)
    );
}

#[tokio::test]
async fn stop_host_on_a_running_coder_host_answers_its_stop_task_on_this_daemon() {
    // Given
    let (data, bin) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let service = a_host_service(&data, &bin);

    // When
    let answer = service
        .stop_host(an_op_on(DEVBOX))
        .await
        .expect("the stop starts")
        .into_inner();

    // Then
    assert!(!answer.task_id.is_empty(), "a task id");
    assert_eq!(answer.task_daemon_instance_id, THIS_DAEMON);
}

#[tokio::test]
async fn start_host_on_an_ssh_host_is_refused_naming_the_host_kind() {
    // Given
    let (data, bin) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let service = a_host_service(&data, &bin);

    // When
    let refused = service
        .start_host(an_op_on("laptop/ssh/build-box"))
        .await
        .expect_err("SSH hosts cannot be started");

    // Then
    assert_eq!(refused.code, Code::FailedPrecondition);
    assert!(
        refused.message.contains("SSH hosts have no lifecycle"),
        "got {:?}",
        refused.message
    );
}

#[tokio::test]
async fn stop_host_on_a_daemon_host_is_refused_naming_the_host_kind() {
    // Given
    let (data, bin) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let service = a_host_service(&data, &bin);

    // When
    let refused = service
        .stop_host(an_op_on(THIS_DAEMON))
        .await
        .expect_err("a daemon host has no lifecycle");

    // Then
    assert_eq!(refused.code, Code::FailedPrecondition);
    assert!(
        refused
            .message
            .contains("a tddy daemon host has no lifecycle"),
        "got {:?}",
        refused.message
    );
}

#[tokio::test]
async fn an_unknown_host_kind_is_not_found() {
    // Given
    let (data, bin) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let service = a_host_service(&data, &bin);

    // When
    let refused = service
        .start_host(an_op_on("laptop/teleport/bastion"))
        .await
        .expect_err("no such kind");

    // Then
    assert_eq!(refused.code, Code::NotFound);
    assert!(
        refused.message.contains("laptop/teleport/bastion"),
        "got {:?}",
        refused.message
    );
}

#[tokio::test]
async fn a_host_whose_parent_is_another_daemon_is_served_by_that_daemon() {
    // Given — the host belongs to the peer daemon
    let (data, bin) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let peer = Arc::new(APeerHoldingTheHost::default());
    let room = CommonRoom::new(
        Arc::clone(&peer) as Arc<dyn PeerForwarder>,
        &DaemonConfig::default(),
    );
    let service = a_host_service(&data, &bin)
        .with_eligible_daemon_source(Arc::new(ThePeerIsOnline))
        .with_common_room(room);
    let peers_host = "workstation-b/coder/coder-3f1c9a52@coder.example.com/ada/gpu-box";

    // When
    let state = service
        .get_host_lifecycle(Request::direct(GetHostLifecycleRequest {
            session_token: TEST_TOKEN.to_string(),
            host_id: peers_host.to_string(),
        }))
        .await
        .expect("the peer answers")
        .into_inner()
        .state
        .expect("a state");

    // Then — the peer was asked, and its answer is the caller's
    let asked = peer.asked.lock().unwrap().clone();
    assert_eq!(asked.len(), 1, "exactly one forward");
    assert_eq!(
        (
            asked[0].0.as_str(),
            asked[0].1.as_str(),
            asked[0].2.host_id.as_str()
        ),
        (PEER, "host.HostService/GetHostLifecycle", peers_host)
    );
    assert_eq!(state.power, HostPowerState::HostPowerStopped as i32);
}
