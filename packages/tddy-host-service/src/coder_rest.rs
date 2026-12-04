//! The Coder REST calls the lifecycle needs: one workspace's detail (its id, its latest build's
//! status and transition, its auto-stop `deadline` and `max_deadline`, its `ttl_ms`), read with the
//! account's session token in the `Coder-Session-Token` header.
//!
//! `GET {url}/api/v2/users/{owner}/workspace/{name}`.
//!
//! Feature: docs/ft/daemon/1-WIP/PRD-2026-12-04-host-roster-coder-lifecycle.md

use async_trait::async_trait;
use tddy_remote_shell::CoderCredentials;

/// One workspace as the lifecycle reads it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CoderWorkspaceDetail {
    /// The workspace UUID the build / ttl / extend endpoints take.
    pub id: String,
    pub owner: String,
    pub name: String,
    /// `latest_build.status`: `pending`, `starting`, `running`, `stopping`, `stopped`, `failed`, …
    pub build_status: String,
    /// `latest_build.transition`: `start`, `stop`, `delete`.
    pub build_transition: String,
    /// `latest_build.deadline`; `None` when zero / absent (manual shutdown).
    pub deadline_unix_ms: Option<u64>,
    /// `latest_build.max_deadline`; `None` when zero / absent.
    pub max_deadline_unix_ms: Option<u64>,
    /// `ttl_ms`; `None` when auto-stop is off.
    pub ttl_ms: Option<u64>,
}

/// Why a Coder REST call did not answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CoderRestError {
    /// 401 / 403: the deployment refused the token or the call, in its own words.
    Rejected(String),
    NotFound(String),
    Unreachable(String),
    /// The deployment answered something this client cannot read.
    Unusable(String),
}

impl std::fmt::Display for CoderRestError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Rejected(why) => f.write_str(why),
            Self::NotFound(what) => write!(f, "no such workspace: {what}"),
            Self::Unreachable(why) => write!(f, "the deployment is unreachable: {why}"),
            Self::Unusable(why) => write!(f, "unusable answer: {why}"),
        }
    }
}

impl std::error::Error for CoderRestError {}

/// The Coder REST seam the lifecycle provider is tested through.
#[async_trait]
pub trait CoderWorkspaceApi: Send + Sync {
    async fn workspace(
        &self,
        credentials: &CoderCredentials,
        owner: &str,
        name: &str,
    ) -> Result<CoderWorkspaceDetail, CoderRestError>;

    /// `PUT /api/v2/workspaces/{id}/ttl {ttl_ms}`: auto-stop after `ttl_ms`, or off with `None`
    /// (#host-roster 7/10). Refuses by default: a client that cannot change a schedule.
    async fn put_ttl(
        &self,
        credentials: &CoderCredentials,
        workspace_id: &str,
        ttl_ms: Option<u64>,
    ) -> Result<(), CoderRestError> {
        let _ = (credentials, workspace_id, ttl_ms);
        Err(CoderRestError::Unusable(NO_SCHEDULE_CLIENT.to_string()))
    }

    /// `PUT /api/v2/workspaces/{id}/extend {deadline}`: move the running build's auto-stop
    /// (#host-roster 7/10). Refuses by default, as [`Self::put_ttl`].
    async fn put_extend(
        &self,
        credentials: &CoderCredentials,
        workspace_id: &str,
        deadline_unix_ms: u64,
    ) -> Result<(), CoderRestError> {
        let _ = (credentials, workspace_id, deadline_unix_ms);
        Err(CoderRestError::Unusable(NO_SCHEDULE_CLIENT.to_string()))
    }
}

/// The refusal of a [`CoderWorkspaceApi`] that cannot change a workspace schedule.
pub const NO_SCHEDULE_CLIENT: &str = "this client cannot change a workspace schedule";

/// The reqwest implementation.
#[derive(Debug, Clone)]
pub struct CoderRestClient {
    client: reqwest::Client,
}

impl CoderRestClient {
    pub fn new(client: reqwest::Client) -> Self {
        Self { client }
    }
}

#[async_trait]
impl CoderWorkspaceApi for CoderRestClient {
    async fn workspace(
        &self,
        credentials: &CoderCredentials,
        owner: &str,
        name: &str,
    ) -> Result<CoderWorkspaceDetail, CoderRestError> {
        let _ = (&self.client, credentials, owner, name);
        todo!("TODO(coder-lifecycle): implement")
    }

    async fn put_ttl(
        &self,
        credentials: &CoderCredentials,
        workspace_id: &str,
        ttl_ms: Option<u64>,
    ) -> Result<(), CoderRestError> {
        let _ = (&self.client, credentials, workspace_id, ttl_ms);
        todo!("TODO(coder-schedule): implement")
    }

    async fn put_extend(
        &self,
        credentials: &CoderCredentials,
        workspace_id: &str,
        deadline_unix_ms: u64,
    ) -> Result<(), CoderRestError> {
        let _ = (&self.client, credentials, workspace_id, deadline_unix_ms);
        todo!("TODO(coder-schedule): implement")
    }
}

/// Read a workspace JSON answer (`codersdk.Workspace`) into its detail.
pub fn workspace_detail_of(json: &str) -> Result<CoderWorkspaceDetail, CoderRestError> {
    let _ = json;
    todo!("TODO(coder-lifecycle): implement")
}

#[cfg(test)]
mod tests {
    use super::*;

    const RUNNING_WITH_DEADLINE: &str = r#"{
        "id": "0f7e2b8c-1b7a-4b6e-9a11-3c2d1e0f9a88",
        "owner_name": "ada",
        "name": "devbox",
        "ttl_ms": 28800000,
        "latest_build": {
            "status": "running",
            "transition": "start",
            "deadline": "2026-12-04T18:30:00Z",
            "max_deadline": "2026-12-05T02:30:00Z"
        }
    }"#;

    const STOPPED_MANUAL_SHUTDOWN: &str = r#"{
        "id": "0f7e2b8c-1b7a-4b6e-9a11-3c2d1e0f9a88",
        "owner_name": "ada",
        "name": "devbox",
        "ttl_ms": null,
        "latest_build": {
            "status": "stopped",
            "transition": "stop",
            "deadline": "0001-01-01T00:00:00Z",
            "max_deadline": "0001-01-01T00:00:00Z"
        }
    }"#;

    #[test]
    fn a_running_workspace_answer_carries_its_id_build_deadline_and_ttl() {
        // When
        let detail = workspace_detail_of(RUNNING_WITH_DEADLINE).expect("a readable answer");

        // Then
        assert_eq!(
            detail,
            CoderWorkspaceDetail {
                id: "0f7e2b8c-1b7a-4b6e-9a11-3c2d1e0f9a88".to_string(),
                owner: "ada".to_string(),
                name: "devbox".to_string(),
                build_status: "running".to_string(),
                build_transition: "start".to_string(),
                deadline_unix_ms: Some(1_796_409_000_000),
                max_deadline_unix_ms: Some(1_796_437_800_000),
                ttl_ms: Some(28_800_000),
            }
        );
    }

    #[test]
    fn a_zero_deadline_and_a_null_ttl_read_as_none() {
        // When
        let detail = workspace_detail_of(STOPPED_MANUAL_SHUTDOWN).expect("a readable answer");

        // Then
        assert_eq!(detail.deadline_unix_ms, None);
        assert_eq!(detail.max_deadline_unix_ms, None);
        assert_eq!(detail.ttl_ms, None);
    }

    #[test]
    fn an_answer_without_a_latest_build_is_unusable() {
        // When
        let refused = workspace_detail_of(r#"{"id": "x", "owner_name": "ada", "name": "devbox"}"#);

        // Then
        assert!(
            matches!(refused, Err(CoderRestError::Unusable(_))),
            "got {refused:?}"
        );
    }
}
