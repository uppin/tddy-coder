//! A Coder host's scheduled shutdown: extended over `PUT /extend`, set by turning auto-stop on
//! (`PUT /ttl`) then extending, cancelled by turning auto-stop off; refused while the workspace is
//! stopped or has no deadline; a Coder refusal returned in Coder's words; the state re-read after
//! each change.
//!
//! The deployment is a fake `CoderWorkspaceApi` that changes its workspace the way Coder does and
//! records the calls.
//!
//! Feature: docs/ft/daemon/1-WIP/PRD-2026-12-04-host-roster-coder-schedule.md

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use pretty_assertions::assert_eq;
use tddy_credentials_api::api::SecretString;
use tddy_host_service::coder_lifecycle::{CoderHostLifecycle, MAX_EXTEND_BY_MS};
use tddy_host_service::coder_rest::{CoderRestError, CoderWorkspaceApi, CoderWorkspaceDetail};
use tddy_host_service::coder_workspaces::CoderCredentials;
use tddy_host_service::host_lifecycle::{HostLifecycle, HostLifecycleError, LifecycleOp};
use tddy_host_service::test_util::{a_deadline, now_unix_ms};
use tddy_remote_shell_api::api::CoderWorkspaceRef;
use tddy_task_api::api::{LoggedProcess, LoggedProcesses, TaskBody};

const DEVBOX: &str = "laptop/coder/coder-3f1c9a52@coder.example.com/ada/devbox";
const WS_ID: &str = "0f7e2b8c-1b7a-4b6e-9a11-3c2d1e0f9a88";
const HOUR: u64 = 60 * 60 * 1000;

/// One workspace that answers like a deployment: `/extend` moves its deadline (or refuses past
/// `refuse_beyond`), `/ttl` sets auto-stop and, when turned off, clears the running build's deadline.
struct ADeployment {
    detail: Mutex<CoderWorkspaceDetail>,
    calls: Mutex<Vec<String>>,
    refuse_beyond: Option<u64>,
}

fn a_deployment(status: &str, deadline: Option<u64>, ttl_ms: Option<u64>) -> Arc<ADeployment> {
    Arc::new(ADeployment {
        detail: Mutex::new(CoderWorkspaceDetail {
            id: WS_ID.to_string(),
            owner: "ada".to_string(),
            name: "devbox".to_string(),
            build_status: status.to_string(),
            build_transition: if status == "stopped" { "stop" } else { "start" }.to_string(),
            deadline_unix_ms: deadline,
            max_deadline_unix_ms: None,
            ttl_ms,
        }),
        calls: Mutex::new(Vec::new()),
        refuse_beyond: None,
    })
}

#[async_trait]
impl CoderWorkspaceApi for ADeployment {
    async fn workspace(
        &self,
        _c: &CoderCredentials,
        _owner: &str,
        _name: &str,
    ) -> Result<CoderWorkspaceDetail, CoderRestError> {
        Ok(self.detail.lock().unwrap().clone())
    }

    async fn put_ttl(
        &self,
        _c: &CoderCredentials,
        workspace_id: &str,
        ttl_ms: Option<u64>,
    ) -> Result<(), CoderRestError> {
        self.calls
            .lock()
            .unwrap()
            .push(format!("PUT /workspaces/{workspace_id}/ttl {ttl_ms:?}"));
        let mut detail = self.detail.lock().unwrap();
        detail.ttl_ms = ttl_ms;
        if ttl_ms.is_none() {
            detail.deadline_unix_ms = None;
        }
        Ok(())
    }

    async fn put_extend(
        &self,
        _c: &CoderCredentials,
        workspace_id: &str,
        deadline_unix_ms: u64,
    ) -> Result<(), CoderRestError> {
        self.calls.lock().unwrap().push(format!(
            "PUT /workspaces/{workspace_id}/extend {deadline_unix_ms}"
        ));
        if self.refuse_beyond.is_some_and(|max| deadline_unix_ms > max) {
            return Err(CoderRestError::Rejected(
                "new deadline is beyond the template's max deadline".to_string(),
            ));
        }
        self.detail.lock().unwrap().deadline_unix_ms = Some(deadline_unix_ms);
        Ok(())
    }
}

fn the_devbox(deployment: Arc<ADeployment>) -> CoderHostLifecycle {
    CoderHostLifecycle::new(
        DEVBOX,
        CoderWorkspaceRef {
            owner: "ada".to_string(),
            name: "devbox".to_string(),
            agent: None,
        },
        CoderCredentials::new(
            "https://coder.example.com",
            SecretString::new("session-token-ada".to_string()),
        ),
        deployment,
        PathBuf::from("/usr/local/bin/coder"),
        Arc::new(NoProgramsRun),
        "laptop",
    )
}

/// A schedule change runs no program.
struct NoProgramsRun;

impl LoggedProcesses for NoProgramsRun {
    fn body_of(&self, process: LoggedProcess) -> Box<dyn TaskBody> {
        panic!("a schedule change runs no program, but {process:?} was asked for")
    }
}

#[tokio::test]
async fn extending_a_running_workspace_moves_its_deadline_by_the_given_time_and_answers_the_new_one(
) {
    // Given
    let deadline = a_deadline();
    let deployment = a_deployment("running", Some(deadline), Some(8 * HOUR));
    let devbox = the_devbox(deployment.clone());

    // When
    let state = devbox.extend_shutdown(HOUR).await.expect("extended");

    // Then
    assert_eq!(state.shutdown_at_unix_ms, Some(deadline + HOUR));
    assert_eq!(
        deployment.calls.lock().unwrap().clone(),
        vec![format!(
            "PUT /workspaces/{WS_ID}/extend {}",
            deadline + HOUR
        )]
    );
}

#[tokio::test]
async fn setting_a_shutdown_on_a_manual_shutdown_workspace_turns_auto_stop_on_and_answers_the_time()
{
    // Given — running with auto-stop off
    let deadline = a_deadline();
    let deployment = a_deployment("running", None, None);
    let devbox = the_devbox(deployment.clone());
    let at = deadline + 3 * HOUR;

    // When
    let state = devbox.set_shutdown(at).await.expect("set");

    // Then — auto-stop was turned on before the deadline was set
    assert_eq!(state.shutdown_at_unix_ms, Some(at));
    let calls = deployment.calls.lock().unwrap().clone();
    assert_eq!(calls.len(), 2, "{calls:?}");
    // The ttl it asked for is `at − now` — clock-derived, so only its presence is pinned here.
    assert!(
        calls[0].starts_with(&format!("PUT /workspaces/{WS_ID}/ttl Some(")),
        "{calls:?}"
    );
    assert_eq!(calls[1], format!("PUT /workspaces/{WS_ID}/extend {at}"));
}

#[tokio::test]
async fn cancelling_turns_auto_stop_off_and_answers_what_coder_now_reports() {
    // Given
    let deployment = a_deployment("running", Some(a_deadline()), Some(8 * HOUR));
    let devbox = the_devbox(deployment.clone());

    // When
    let state = devbox.cancel_shutdown().await.expect("cancelled");

    // Then
    assert_eq!(state.shutdown_at_unix_ms, None);
    assert_eq!(
        deployment.calls.lock().unwrap().clone(),
        vec![format!("PUT /workspaces/{WS_ID}/ttl None")]
    );
}

#[tokio::test]
async fn each_schedule_operation_on_a_stopped_workspace_is_refused_as_not_running() {
    // Given
    let deployment = a_deployment("stopped", None, Some(8 * HOUR));
    let devbox = the_devbox(deployment.clone());

    // When
    let refusals = [
        devbox
            .set_shutdown(a_deadline())
            .await
            .expect_err("stopped"),
        devbox.extend_shutdown(HOUR).await.expect_err("stopped"),
        devbox.cancel_shutdown().await.expect_err("stopped"),
    ];

    // Then
    for (refused, op) in refusals.into_iter().zip([
        LifecycleOp::SetShutdown,
        LifecycleOp::ExtendShutdown,
        LifecycleOp::CancelShutdown,
    ]) {
        assert_eq!(
            refused,
            HostLifecycleError::NotApplicable {
                op,
                reason: "the workspace is not running".to_string()
            }
        );
    }
    assert!(
        deployment.calls.lock().unwrap().is_empty(),
        "nothing was sent to Coder"
    );
}

#[tokio::test]
async fn extending_a_workspace_with_no_deadline_is_refused() {
    // Given
    let devbox = the_devbox(a_deployment("running", None, None));

    // When
    let refused = devbox.extend_shutdown(HOUR).await.expect_err("no deadline");

    // Then
    assert_eq!(
        refused,
        HostLifecycleError::NotApplicable {
            op: LifecycleOp::ExtendShutdown,
            reason: "the workspace has no scheduled shutdown to extend".to_string(),
        }
    );
}

#[tokio::test]
async fn a_coder_refusal_is_returned_with_coders_message() {
    // Given — the template's max deadline is one hour out
    let deadline = a_deadline();
    let deployment = Arc::new(ADeployment {
        refuse_beyond: Some(deadline + HOUR),
        ..Arc::try_unwrap(a_deployment("running", Some(deadline), Some(8 * HOUR)))
            .ok()
            .expect("unshared")
    });
    let devbox = the_devbox(deployment);

    // When
    let refused = devbox
        .extend_shutdown(4 * HOUR)
        .await
        .expect_err("beyond the max deadline");

    // Then
    assert_eq!(
        refused,
        HostLifecycleError::Rejected(
            "new deadline is beyond the template's max deadline".to_string()
        )
    );
}

#[test]
fn a_coder_host_advertises_set_extend_and_cancel() {
    // Given
    let devbox = the_devbox(a_deployment("running", Some(a_deadline()), Some(8 * HOUR)));

    // When
    let capabilities = devbox.capabilities();

    // Then
    assert!(capabilities.set_shutdown, "set_shutdown");
    assert!(capabilities.extend_shutdown, "extend_shutdown");
    assert!(capabilities.cancel_shutdown, "cancel_shutdown");
}

#[tokio::test]
async fn setting_a_shutdown_in_the_past_is_refused_and_nothing_is_sent_to_coder() {
    // Given — a running workspace and a time an hour behind this run
    let deployment = a_deployment("running", Some(a_deadline()), Some(8 * HOUR));
    let devbox = the_devbox(deployment.clone());
    let at = now_unix_ms() - HOUR;

    // When
    let refused = devbox.set_shutdown(at).await.expect_err("in the past");

    // Then
    assert_eq!(
        refused,
        HostLifecycleError::NotApplicable {
            op: LifecycleOp::SetShutdown,
            reason: "the time is in the past".to_string(),
        }
    );
    assert!(
        deployment.calls.lock().unwrap().is_empty(),
        "nothing was sent to Coder"
    );
}

#[tokio::test]
async fn extending_by_more_than_24_hours_is_refused_and_nothing_is_sent_to_coder() {
    // Given
    let deployment = a_deployment("running", Some(a_deadline()), Some(8 * HOUR));
    let devbox = the_devbox(deployment.clone());

    // When
    let refused = devbox
        .extend_shutdown(MAX_EXTEND_BY_MS + 1)
        .await
        .expect_err("beyond the limit");

    // Then
    assert_eq!(
        refused,
        HostLifecycleError::NotApplicable {
            op: LifecycleOp::ExtendShutdown,
            reason: "the extension is more than the 24 hours a shutdown can be extended by"
                .to_string(),
        }
    );
    assert!(
        deployment.calls.lock().unwrap().is_empty(),
        "nothing was sent to Coder"
    );
}
