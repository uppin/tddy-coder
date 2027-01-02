//! The coder's session participant is served through the `SessionParticipantHost` port — PRD
//! `docs/ft/coder/1-WIP/PRD-2026-10-16-livekit-satellite-coder-participant.md`. In memory: no
//! LiveKit.

use std::sync::{Arc, Mutex};

use pretty_assertions::assert_eq;
use tddy_coder::participant_host::{
    ParticipantAuth, ParticipantJoin, ParticipantOptions, ServedParticipant, SessionParticipantHost,
};
use tddy_coder::rpc_surfaces::{GrpcSurface, PresenterViews, RoomSurface, RpcSurfaces, WebSignIn};
use tddy_coder::session_participant::terminal_session_service::SessionTerminals;
use tddy_coder::session_participant::{
    spawn_session_participant_with, SessionParticipantOptions, ToolDef, ToolExecutor, ToolOutcome,
};

struct EchoExecutor;

#[async_trait::async_trait]
impl ToolExecutor for EchoExecutor {
    async fn execute(&self, _tool_name: &str, args_json: &str) -> ToolOutcome {
        ToolOutcome {
            result_json: args_json.to_string(),
            is_error: false,
            error_message: String::new(),
            job_id: String::new(),
            job_running: false,
        }
    }
}

/// The participant's spawner: nothing here starts a terminal.
struct UnusedPtySpawner;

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
        unreachable!("no test here starts a terminal")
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
        unreachable!("no test here adopts a terminal")
    }
}

/// The participant's surfaces: its session entries as they are. A session participant serves no
/// other transport.
struct SessionEntriesOnly;

impl RpcSurfaces for SessionEntriesOnly {
    fn grpc(&self, _surface: GrpcSurface) -> tonic::service::Routes {
        unreachable!("a session participant serves no gRPC port")
    }
    fn stdio(&self, _views: PresenterViews) -> Arc<dyn tddy_rpc::RpcService> {
        unreachable!("a session participant serves nothing over stdio")
    }
    fn web(
        &self,
        _sign_in: Option<WebSignIn<'_>>,
        _token_service: Option<tddy_rpc::ServiceEntry>,
    ) -> tddy_rpc::MultiRpcService {
        unreachable!("a session participant serves no web port")
    }
    fn room(&self, _surface: RoomSurface) -> tddy_rpc::MultiRpcService {
        unreachable!("a spawned session participant serves no presenter")
    }
    fn session(&self, entries: Vec<tddy_rpc::ServiceEntry>) -> tddy_rpc::MultiRpcService {
        tddy_rpc::MultiRpcService::new(entries)
    }
    fn terminals(&self, _session: SessionTerminals) -> tddy_rpc::ServiceEntry {
        tddy_rpc::ServiceEntry {
            name: "terminal_session.TerminalSessionService",
            service: Arc::new(tddy_rpc::MultiRpcService::new(Vec::new())),
        }
    }
}

/// Records what it was asked to serve and serves nothing.
#[derive(Default)]
struct RecordingHost {
    served: Mutex<Vec<(ParticipantJoin, bool, bool)>>,
}

#[async_trait::async_trait]
impl SessionParticipantHost for RecordingHost {
    async fn serve(
        &self,
        join: ParticipantJoin,
        _surface: tddy_rpc::MultiRpcService,
        options: ParticipantOptions,
    ) -> Result<ServedParticipant, String> {
        self.served
            .lock()
            .unwrap()
            .push((join, options.reconnect, options.metadata.is_some()));
        Ok(ServedParticipant::new(tokio::spawn(async {})))
    }
}

#[tokio::test]
async fn a_session_participant_serves_once_under_its_session_identity_with_its_token() {
    // Given a host, and a session's participant options
    let host = Arc::new(RecordingHost::default());
    let tool_calls = tempfile::tempdir().unwrap();
    let opts = SessionParticipantOptions {
        fs: tddy_fs_testing::disk_fs(),
        session_id: "1780828020298-abc".to_string(),
        daemon_instance_id: "host".to_string(),
        session_token: "a-session-token".to_string(),
        tool_calls_path: tool_calls.path().join("tool-calls.jsonl"),
        tools: vec![ToolDef {
            name: "Echo".to_string(),
            description: "Echo a message".to_string(),
            input_schema_json: r#"{"type":"object"}"#.to_string(),
        }],
        executor: Arc::new(EchoExecutor),
        worktree: tool_calls.path().to_path_buf(),
        tasks: std::sync::Arc::new(tddy_task_contract::MemTasks::new()),
        pty: Arc::new(UnusedPtySpawner),
        surfaces: Arc::new(SessionEntriesOnly),
    };
    let (_metadata_tx, metadata_rx) = tokio::sync::watch::channel(String::new());

    // When the session participant is spawned through the host
    spawn_session_participant_with(
        "ws://10.0.0.5:7880",
        "a-room-token",
        "session-host-1780828020298-abc",
        opts,
        metadata_rx,
        &*host,
    )
    .await
    .expect("the host serves it");

    // Then it served once, at that URL, as that identity, with the token it was given, publishing
    // its metadata
    assert_eq!(
        *host.served.lock().unwrap(),
        vec![(
            ParticipantJoin {
                url: "ws://10.0.0.5:7880".to_string(),
                identity: "session-host-1780828020298-abc".to_string(),
                auth: ParticipantAuth::Token("a-room-token".to_string()),
            },
            false,
            true
        )]
    );
}

#[test]
fn a_coder_with_api_credentials_serves_its_surface_with_reconnect() {
    // Given API credentials and no room token
    // When the coder decides how to join
    let (join, reconnect) = tddy_coder::participant_host::participant_join_from_cli(
        "ws://10.0.0.5:7880",
        "tddy-lobby",
        "coder-1780828020298-abc",
        None,
        Some(("devkey", "a-secret")),
    );

    // Then it joins by minting its own token, and reconnects
    assert_eq!(
        (join, reconnect),
        (
            ParticipantJoin {
                url: "ws://10.0.0.5:7880".to_string(),
                identity: "coder-1780828020298-abc".to_string(),
                auth: ParticipantAuth::Credentials {
                    api_key: "devkey".to_string(),
                    api_secret: "a-secret".to_string(),
                    room: "tddy-lobby".to_string(),
                    ttl: std::time::Duration::from_secs(6 * 3600),
                },
            },
            true
        )
    );
}

#[test]
fn a_coder_given_only_a_token_serves_once_with_that_token() {
    // Given only a room token
    // When the coder decides how to join
    let (join, reconnect) = tddy_coder::participant_host::participant_join_from_cli(
        "ws://10.0.0.5:7880",
        "tddy-lobby",
        "coder-1780828020298-abc",
        Some("a-room-token"),
        None,
    );

    // Then it joins with that token, once, without reconnecting
    assert_eq!(
        (join, reconnect),
        (
            ParticipantJoin {
                url: "ws://10.0.0.5:7880".to_string(),
                identity: "coder-1780828020298-abc".to_string(),
                auth: ParticipantAuth::Token("a-room-token".to_string()),
            },
            false
        )
    );
}
