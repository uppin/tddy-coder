//! Starting the process of a session as one of this host's OS users.

use std::fmt;
use std::path::Path;
use std::time::Duration;

use async_trait::async_trait;
use tddy_daemon_kernel_config::livekit_creds::LiveKitCreds;

/// Result of spawning a session.
#[derive(Debug, serde::Serialize, serde::Deserialize)]
pub struct SpawnResult {
    pub session_id: String,
    pub livekit_room: String,
    pub livekit_server_identity: String,
    pub livekit_url: String,
    pub pid: u32,
    /// gRPC listen port for the spawned `tddy-coder --daemon` child (localhost observer / TddyRemote).
    pub grpc_port: u16,
}

/// Optional flags for a session spawn (session identity, agent, mouse).
#[derive(Debug, Clone, Copy, Default)]
pub struct SpawnOptions<'a> {
    pub resume_session_id: Option<&'a str>,
    /// When starting a new session (no `resume_session_id`), use this id instead of generating one
    /// (e.g. Telegram pre-created `~/.tddy/sessions/<id>`).
    pub new_session_id: Option<&'a str>,
    pub project_id: Option<&'a str>,
    pub agent: Option<&'a str>,
    /// The already-resolved `SpecializedAgentDef` for `agent`, as JSON, when this daemon resolved
    /// the name against a source the child cannot read for itself — its registry assistants.
    /// Without it a registry-defined agent would reach the child as a name it cannot resolve.
    ///
    /// It does **not** travel on argv: it is written to a file in the session's directory, and the
    /// child is passed `--agent-def-path <file>`.
    pub agent_def_json: Option<&'a str>,
    /// The session's provider route (`tddy_agent_backend::provider_route_file`), as JSON. Like
    /// `agent_def_json` it carries a credential, so it never travels on argv or in the environment:
    /// it is written to a file too, and the child is passed `--provider-route-path <file>`.
    pub provider_route_json: Option<&'a str>,
    pub mouse: bool,
    /// Passed to spawned `tddy-coder` as `--recipe` when non-empty (e.g. `bugfix`).
    pub recipe: Option<&'a str>,
    /// Back-reference to the orchestrating PR-stack session. Passed as `--stack-parent <id>`.
    pub work_queue_parent: Option<&'a str>,
    /// The planned node of that orchestrator's stack this session materializes. Passed as
    /// `--stack-node-id <id>`, and published by the child in its participant metadata — which is
    /// the only way a PR-Stack view on another host can tell this session apart from any other
    /// session of the same orchestrator (D37).
    pub work_item_id: Option<&'a str>,
    /// Model for tool-session model selection. Passed to spawned `tddy-coder` as `--model` when set.
    pub model: Option<&'a str>,
    /// Per-session unix socket path the daemon listens on for the reverse `HostSessionService`
    /// (used for `spawn_conversation` from a tddy-coder session). Passed to the child as
    /// `--host-session-socket <path>`. A plain string, so it crosses the `spawn_worker` JSON-IPC
    /// boundary trivially (unlike OS fds). `None` keeps the legacy wiring with no reverse channel.
    pub host_session_socket: Option<&'a str>,
    /// The commit identity the child's agent authors under: the `GIT_AUTHOR_*` /
    /// `GIT_COMMITTER_*` pairs of the account the session's project acts as, resolved by the daemon
    /// (empty when the project resolves to none, which leaves the checkout's own identity in force).
    ///
    /// **Never a credential.** Only `tddy_spawn::spawner::SESSION_GIT_ENVIRONMENT_KEYS` are
    /// accepted (the spawn refuses anything else), because this rides the supervisor wire,
    /// whose `env` carries arbitrary variables. The account's token reaches a session's tools per
    /// call, over the toolcall socket — never through the child's environment.
    pub git_environment: &'a [(String, String)],
}

/// The process of one session, as its caller decided it. What the host's own configuration decides
/// (log routing, data directory, startup watch, deadline) is the spawner's.
#[derive(Debug, Clone, Copy)]
pub struct SessionSpawnRequest<'a> {
    pub os_user: &'a str,
    pub tool_path: &'a str,
    pub repo_path: &'a Path,
    pub livekit: &'a LiveKitCreds,
    pub options: SpawnOptions<'a>,
}

/// Why no session process was started.
#[derive(Debug)]
pub enum SessionSpawnError {
    /// The spawn did not answer within the host's deadline. `via` names the service that was asked,
    /// `None` when this daemon spawns for itself.
    TimedOut {
        via: Option<&'static str>,
        after: Duration,
    },
    /// It was refused or it failed.
    Failed(anyhow::Error),
}

impl fmt::Display for SessionSpawnError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SessionSpawnError::TimedOut {
                via: Some(via),
                after,
            } => write!(f, "spawn via {via} timed out after {after:?}"),
            SessionSpawnError::TimedOut { via: None, after } => {
                write!(f, "spawn timed out after {after:?}")
            }
            // Delegated, so that `{:#}` shows the chain as the error itself would.
            SessionSpawnError::Failed(error) => fmt::Display::fmt(error, f),
        }
    }
}

impl std::error::Error for SessionSpawnError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            SessionSpawnError::TimedOut { .. } => None,
            SessionSpawnError::Failed(error) => error.chain().nth(1),
        }
    }
}

/// Starts the processes of sessions as this host's OS users. A process that cannot be started as
/// its user is an error, never one started as the daemon's own user instead.
#[async_trait]
pub trait SessionSpawner: Send + Sync {
    /// Start it, and answer once it has outlived the host's startup watch.
    async fn spawn_session(
        &self,
        request: SessionSpawnRequest<'_>,
    ) -> Result<SpawnResult, SessionSpawnError>;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn a_refusal_with_a_cause() -> SessionSpawnError {
        SessionSpawnError::Failed(anyhow::anyhow!("request denied").context("start the session"))
    }

    #[test]
    fn a_supervised_timeout_names_the_supervisor() {
        // Given
        let error = SessionSpawnError::TimedOut {
            via: Some("tddy-supervisor"),
            after: Duration::from_secs(300),
        };

        // When
        let text = error.to_string();

        // Then
        assert_eq!(text, "spawn via tddy-supervisor timed out after 300s");
    }

    #[test]
    fn a_timeout_of_the_daemons_own_spawn_names_nobody() {
        // Given
        let error = SessionSpawnError::TimedOut {
            via: None,
            after: Duration::from_secs(300),
        };

        // When
        let text = error.to_string();

        // Then
        assert_eq!(text, "spawn timed out after 300s");
    }

    #[test]
    fn a_failure_shows_its_errors_own_text() {
        // Given
        let error = a_refusal_with_a_cause();

        // When
        let text = error.to_string();

        // Then
        assert_eq!(text, "start the session");
    }

    #[test]
    fn a_failure_keeps_its_chain_once() {
        // Given
        let error = a_refusal_with_a_cause();

        // When
        let alternate = format!("{error:#}");
        let wrapped = format!("{:#}", anyhow::Error::new(error));

        // Then
        assert_eq!(alternate, "start the session: request denied");
        assert_eq!(wrapped, "start the session: request denied");
    }
}
