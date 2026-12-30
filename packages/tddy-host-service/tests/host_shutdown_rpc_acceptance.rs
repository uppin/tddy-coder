//! `ExtendHostShutdown` answers the state after the change; `SetHostShutdown` on an SSH host is
//! refused naming the host kind.
//!
//! Feature: docs/ft/daemon/1-WIP/PRD-2026-12-04-host-roster-coder-schedule.md

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use pretty_assertions::assert_eq;
use tddy_credentials_api::api::SecretString;
use tddy_daemon_kernel_config::DaemonConfig;
use tddy_host_service::coder_lifecycle::CoderHostLifecycle;
use tddy_host_service::coder_rest::{CoderRestError, CoderWorkspaceApi, CoderWorkspaceDetail};
use tddy_host_service::coder_workspaces::CoderCredentials;
use tddy_host_service::host_lifecycle::{
    HostLifecycle, HostLifecycleError, HostLifecycleKind, HostLifecycles,
};
use tddy_host_service::test_util::{a_deadline, test_config, test_user_resolver, TEST_TOKEN};
use tddy_host_service::HostServiceImpl;
use tddy_remote_shell_api::api::CoderWorkspaceRef;
use tddy_rpc::{Code, Request};
use tddy_service_interface::proto::host::{
    CancelHostShutdownRequest, ExtendHostShutdownRequest, HostService, SetHostShutdownRequest,
};
use tddy_task_api::api::{LoggedProcess, LoggedProcesses, TaskBody};

const DEVBOX: &str = "laptop/coder/coder-3f1c9a52@coder.example.com/ada/devbox";
const HOUR: u64 = 60 * 60 * 1000;

/// One running devbox whose schedule the deployment's extend and ttl calls move the way Coder's
/// do: `/extend` sets the deadline, `/ttl` sets auto-stop and, turned off, clears the deadline.
struct ARunningDevbox {
    deadline: Mutex<Option<u64>>,
    ttl_ms: Mutex<Option<u64>>,
}

#[async_trait]
impl CoderWorkspaceApi for ARunningDevbox {
    async fn workspace(
        &self,
        _c: &CoderCredentials,
        _o: &str,
        _n: &str,
    ) -> Result<CoderWorkspaceDetail, CoderRestError> {
        Ok(CoderWorkspaceDetail {
            id: "ws-1".to_string(),
            owner: "ada".to_string(),
            name: "devbox".to_string(),
            build_status: "running".to_string(),
            build_transition: "start".to_string(),
            deadline_unix_ms: *self.deadline.lock().unwrap(),
            max_deadline_unix_ms: None,
            ttl_ms: *self.ttl_ms.lock().unwrap(),
        })
    }

    async fn put_ttl(
        &self,
        _c: &CoderCredentials,
        _id: &str,
        ttl_ms: Option<u64>,
    ) -> Result<(), CoderRestError> {
        *self.ttl_ms.lock().unwrap() = ttl_ms;
        if ttl_ms.is_none() {
            *self.deadline.lock().unwrap() = None;
        }
        Ok(())
    }

    async fn put_extend(
        &self,
        _c: &CoderCredentials,
        _id: &str,
        deadline_unix_ms: u64,
    ) -> Result<(), CoderRestError> {
        *self.deadline.lock().unwrap() = Some(deadline_unix_ms);
        Ok(())
    }
}

/// A schedule change runs no program.
struct NoProgramsRun;

impl LoggedProcesses for NoProgramsRun {
    fn body_of(&self, process: LoggedProcess) -> Box<dyn TaskBody> {
        panic!("a schedule change runs no program, but {process:?} was asked for")
    }
}

struct TheDevboxKind(Arc<ARunningDevbox>);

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
                SecretString::new("t".to_string()),
            ),
            self.0.clone(),
            PathBuf::from("/usr/local/bin/coder"),
            Arc::new(NoProgramsRun),
            "laptop",
        )))
    }
}

fn a_host_service(data: &tempfile::TempDir, deadline: u64) -> HostServiceImpl {
    HostServiceImpl::new(
        DaemonConfig {
            daemon_instance_id: Some("laptop".to_string()),
            ..test_config()
        },
        data.path(),
        test_user_resolver(),
        tddy_fs_testing::disk_fs(),
    )
    .with_host_lifecycles(Arc::new(HostLifecycles::new(Arc::new(TheDevboxKind(
        Arc::new(ARunningDevbox {
            deadline: Mutex::new(Some(deadline)),
            ttl_ms: Mutex::new(Some(8 * HOUR)),
        }),
    )))))
}

#[tokio::test]
async fn extend_host_shutdown_answers_the_state_after_the_change() {
    // Given
    let deadline = a_deadline();
    let data = tempfile::tempdir().unwrap();
    let service = a_host_service(&data, deadline);

    // When
    let state = service
        .extend_host_shutdown(Request::direct(ExtendHostShutdownRequest {
            session_token: TEST_TOKEN.to_string(),
            host_id: DEVBOX.to_string(),
            by_ms: HOUR,
        }))
        .await
        .expect("extended")
        .into_inner()
        .state
        .expect("a state");

    // Then
    assert_eq!(state.shutdown_at_unix_ms, Some(deadline + HOUR));
}

#[tokio::test]
async fn set_host_shutdown_answers_the_state_after_the_change() {
    // Given
    let deadline = a_deadline();
    let data = tempfile::tempdir().unwrap();
    let service = a_host_service(&data, deadline);
    let at = deadline + 2 * HOUR;

    // When
    let state = service
        .set_host_shutdown(Request::direct(SetHostShutdownRequest {
            session_token: TEST_TOKEN.to_string(),
            host_id: DEVBOX.to_string(),
            at_unix_ms: at,
        }))
        .await
        .expect("set")
        .into_inner()
        .state
        .expect("a state");

    // Then
    assert_eq!(state.shutdown_at_unix_ms, Some(at));
}

#[tokio::test]
async fn cancel_host_shutdown_answers_the_state_after_the_change() {
    // Given
    let deadline = a_deadline();
    let data = tempfile::tempdir().unwrap();
    let service = a_host_service(&data, deadline);

    // When
    let state = service
        .cancel_host_shutdown(Request::direct(CancelHostShutdownRequest {
            session_token: TEST_TOKEN.to_string(),
            host_id: DEVBOX.to_string(),
        }))
        .await
        .expect("cancelled")
        .into_inner()
        .state
        .expect("a state");

    // Then — the ttl went off, and Coder now reports no deadline for the running build
    assert_eq!(state.shutdown_at_unix_ms, None);
}

#[tokio::test]
async fn set_host_shutdown_on_an_ssh_host_is_refused_naming_the_host_kind() {
    // Given
    let data = tempfile::tempdir().unwrap();
    let service = a_host_service(&data, a_deadline());

    // When
    let refused = service
        .set_host_shutdown(Request::direct(SetHostShutdownRequest {
            session_token: TEST_TOKEN.to_string(),
            host_id: "laptop/ssh/build-box".to_string(),
            at_unix_ms: a_deadline(),
        }))
        .await
        .expect_err("SSH hosts have no schedule");

    // Then
    assert_eq!(refused.code, Code::FailedPrecondition);
    assert!(
        refused.message.contains("SSH hosts have no lifecycle"),
        "got {:?}",
        refused.message
    );
}
