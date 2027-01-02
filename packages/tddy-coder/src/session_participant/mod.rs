//! Session-participant module — the tddy-coder process serves session-scoped RPCs (tools,
//! terminal control) from its own LiveKit participant and publishes `session` metadata.
//!
//! Three coordinates, registered together by [`session_service_entries`]:
//!
//! * `exec_tools.ExecToolService` — the session's tools and its tool calls, served here.
//! * `terminal_session.TerminalSessionService` — the terminal family, served by
//!   [`terminal_session_service`] from `tddy-terminal-rpc`'s own handlers, so this process and the
//!   daemon answer one session identically. `#unbundle` node 6 moved the terminal streaming off
//!   `the pre-unbundle monolithic RPC coordinate` here for that reason.
//! * `activity.ActivityService` — the session's activity stream and its ACP replay, served by
//!   [`activity_service`]. `#unbundle` node 7 moved families M and N off
//!   `the pre-unbundle monolithic RPC coordinate`, and this participant moved with them in the same PR: the two
//!   servers of one session have to answer it the same way.
//!
//! `DeleteSession` / `SignalSession` are **not** served here: the web routes them directly to the
//! daemon participant (`daemon-{instanceId}`), which owns process teardown and must be reachable
//! even when the coder participant is stuck (changeset `2026-07-12-fast-session-change`).

pub mod acp_transcript;
pub mod activity_service;
pub mod connection_service_participant;
pub mod exec_tool_service;
pub mod metadata_publisher;
pub mod pending_question;
pub mod terminal_manager;
pub mod terminal_session_adapter;
pub mod terminal_session_service;

pub use acp_transcript::{append_frames_for_event, frame_for_event, spawn_acp_transcript_writer};
pub use activity_service::coder_activity_entry;
pub use connection_service_participant::{
    coder_session_tool_catalog, coder_session_tool_catalog_full, CoderSessionToolExecutor,
    SessionConnectionService, ToolDef, ToolExecutor, ToolOutcome,
};
pub use exec_tool_service::coder_exec_tool_entry;
pub use metadata_publisher::{
    session_metadata_json, spawn_session_metadata_tap, SessionMetadata, SessionMetadataSeed,
};
pub use terminal_session_service::coder_terminal_session_entry;

use std::sync::Arc;

use tokio::sync::watch;

use tddy_rpc::ServiceEntry;

use crate::rpc_surfaces::RpcSurfaces;

/// Buffer size for the `StreamSessionActivity` server-stream bridge (snapshot rows + live tail).
pub(crate) const AGENT_ACTIVITY_CHANNEL_CAPACITY: usize = 256;

/// Options for spawning a session participant. `tools` + `executor` are injected by `run.rs`
/// (production wires the shared tool engine; tests wire a fake).
#[derive(Clone)]
pub struct SessionParticipantOptions {
    /// The filesystem it reads and writes through.
    pub fs: std::sync::Arc<dyn tddy_fs_contract::Fs>,
    pub session_id: String,
    pub daemon_instance_id: String,
    pub session_token: String,
    pub tool_calls_path: std::path::PathBuf,
    pub tools: Vec<ToolDef>,
    pub executor: Arc<dyn ToolExecutor>,
    /// Session worktree where started bash terminals are spawned (the coder's agent working dir).
    pub worktree: std::path::PathBuf,
    /// The task source the wiring hands this participant: its terminals spawn on it.
    pub tasks: std::sync::Arc<dyn tddy_task_api::api::Tasks>,
    /// What spawns those terminals.
    pub pty: std::sync::Arc<dyn tddy_pty_api::api::PtySpawner>,
    /// What builds the surface it serves.
    pub surfaces: std::sync::Arc<dyn crate::rpc_surfaces::RpcSurfaces>,
}

/// Handle returned by [`spawn_session_participant_with`]. Dropping it does **not** cancel the
/// participant — the connection + metadata watcher run in spawned tasks. The handle keeps the
/// served participant for a future graceful-shutdown wiring.
pub struct SessionParticipantHandle {
    _served: crate::participant_host::ServedParticipant,
}

/// Spawn the session's room participant through `host`, serving the session-scoped RPC coordinates
/// and publishing `session` metadata from `metadata_rx`.
///
/// Joins `ws_url` as `identity` with `session_token`, once (no reconnect). The identity is
/// `session-{daemon_instance_id}-{session_id}` (built by the caller), and the token must authorize
/// it for the target room.
pub async fn spawn_session_participant_with(
    ws_url: &str,
    session_token: &str,
    identity: &str,
    opts: SessionParticipantOptions,
    metadata_rx: watch::Receiver<String>,
    host: &dyn crate::participant_host::SessionParticipantHost,
) -> anyhow::Result<SessionParticipantHandle> {
    // The agent-activity log lives alongside `tool-calls.jsonl` in the session directory.
    let agent_activity_dir = opts
        .tool_calls_path
        .parent()
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| std::path::PathBuf::from("."));
    let svc = Arc::new(SessionConnectionService {
        fs: opts.fs.clone(),
        session_id: opts.session_id.clone(),
        session_token: opts.session_token.clone(),
        tool_calls_path: opts.tool_calls_path.clone(),
        tools: opts.tools.clone(),
        executor: opts.executor.clone(),
        worktree: opts.worktree.clone(),
        terminal_manager: Arc::new(terminal_manager::TerminalManager::new(
            opts.tasks.clone(),
            opts.pty.clone(),
        )),
        agent_activity_dir,
        // This spawn path has no presenter broadcast wired; served as snapshot-only. `run.rs`
        // (the production coder participant) wires the live presenter channel directly.
        presenter_events: None,
    });
    let multi = opts
        .surfaces
        .session(session_service_entries_from(svc, &*opts.surfaces));

    let served = host
        .serve(
            crate::participant_host::ParticipantJoin {
                url: ws_url.to_string(),
                identity: identity.to_string(),
                auth: crate::participant_host::ParticipantAuth::Token(session_token.to_string()),
            },
            multi,
            crate::participant_host::ParticipantOptions {
                metadata: Some(metadata_rx),
                codex_oauth_watch: None,
                projects_registry_dir: None,
                reconnect: false,
                shutdown: Arc::new(std::sync::atomic::AtomicBool::new(false)),
            },
        )
        .await
        .map_err(|e| anyhow::anyhow!("session participant connect (identity={identity}): {e}"))?;

    log::info!(
        target: "tddy_coder::session_participant",
        "session participant '{}' connected for session {}",
        identity,
        opts.session_id
    );

    Ok(SessionParticipantHandle { _served: served })
}

/// The three [`ServiceEntry`]s a coder session participant registers, backed by one `svc`.
///
/// Used by `run.rs`, where the coder's own participant identity *is* the session participant
/// (`daemon-{instanceId}-{sessionId}`), and by [`spawn_session_participant_with`].
///
/// One entry per coordinate rather than one service registered under three names, because each
/// dispatches on the method alone: a single service answering at every coordinate would serve
/// `ListExecTools` on `terminal_session.TerminalSessionService` and `StreamAcpReplay` on
/// `exec_tools.ExecToolService`, which is the opposite of moving the family. All are built from
/// the same `svc`, so they address one terminal manager, one lease and one transcript.
#[must_use]
pub fn session_service_entries(
    svc: SessionConnectionService,
    surfaces: &dyn RpcSurfaces,
) -> Vec<ServiceEntry> {
    session_service_entries_from(Arc::new(svc), surfaces)
}

/// The spawner of the unit tests' terminal managers: none of them starts a terminal. The suites
/// that do live in `tddy-coder-cli`, the wiring that builds the real spawner.
#[cfg(test)]
pub(crate) struct UnusedPtySpawner;

#[cfg(test)]
#[async_trait::async_trait]
impl tddy_pty_api::api::PtySpawner for UnusedPtySpawner {
    async fn spawn_with_exit_hook(
        &self,
        _tasks: &dyn tddy_task_api::api::Tasks,
        _pty_registry: &tddy_pty_api::api::PtyRegistry,
        _spec: tddy_pty_api::api::PtySpawnSpec,
        _ready_tx: tokio::sync::oneshot::Sender<Result<tddy_pty_api::api::PtyReady, String>>,
        _exit_hook: Option<tddy_pty_api::api::PtyExitHook>,
    ) -> Arc<tddy_task_api::api::TaskHandle> {
        unreachable!("no unit test starts a terminal")
    }

    #[cfg(unix)]
    async fn adopt_with_exit_hook(
        &self,
        _tasks: &dyn tddy_task_api::api::Tasks,
        _pty_registry: &tddy_pty_api::api::PtyRegistry,
        _adopted: tddy_pty_api::api::AdoptedPtySpec,
        _ready_tx: tokio::sync::oneshot::Sender<Result<tddy_pty_api::api::PtyReady, String>>,
        _exit_hook: Option<tddy_pty_api::api::PtyExitHook>,
    ) -> Arc<tddy_task_api::api::TaskHandle> {
        unreachable!("no unit test adopts a terminal")
    }
}

/// The surfaces of the unit tests: their terminal entry serves nothing. The suites that reach the
/// terminal service live in `tddy-coder-cli`, the wiring that builds it.
#[cfg(test)]
pub(crate) struct UnusedSurfaces;

#[cfg(test)]
impl RpcSurfaces for UnusedSurfaces {
    fn grpc(&self, _surface: crate::rpc_surfaces::GrpcSurface) -> tonic::service::Routes {
        unreachable!("no unit test serves a gRPC port")
    }
    fn stdio(&self, _views: crate::rpc_surfaces::PresenterViews) -> Arc<dyn tddy_rpc::RpcService> {
        unreachable!("no unit test serves stdio")
    }
    fn web(
        &self,
        _sign_in: Option<crate::rpc_surfaces::WebSignIn<'_>>,
        _token_service: Option<ServiceEntry>,
    ) -> tddy_rpc::MultiRpcService {
        unreachable!("no unit test serves a web port")
    }
    fn room(&self, _surface: crate::rpc_surfaces::RoomSurface) -> tddy_rpc::MultiRpcService {
        unreachable!("no unit test serves a room")
    }
    fn session(&self, entries: Vec<ServiceEntry>) -> tddy_rpc::MultiRpcService {
        tddy_rpc::MultiRpcService::new(entries)
    }
    fn terminals(&self, _session: terminal_session_service::SessionTerminals) -> ServiceEntry {
        ServiceEntry {
            name: "terminal_session.TerminalSessionService",
            service: Arc::new(tddy_rpc::MultiRpcService::new(Vec::new())),
        }
    }
}

/// [`session_service_entries`] over a service the caller already shares.
fn session_service_entries_from(
    svc: Arc<SessionConnectionService>,
    surfaces: &dyn RpcSurfaces,
) -> Vec<ServiceEntry> {
    vec![
        exec_tool_service::coder_exec_tool_entry(Arc::clone(&svc)),
        activity_service::coder_activity_entry(Arc::clone(&svc)),
        terminal_session_service::coder_terminal_session_entry(svc, surfaces),
    ]
}
