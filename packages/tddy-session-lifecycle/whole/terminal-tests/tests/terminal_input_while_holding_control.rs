//! Acceptance: a screen that holds the session's control lease can type.
//!
//! The reported failure: terminal input comes back refused — "terminal controlled by another
//! screen" — while the very screen that sent it holds the lease. These tests replay, at the RPC
//! surface, the exact sequence the web performs on a host-served session:
//!
//!   1. the terminal stream opens before the claim resolves (its opening message carries no token —
//!      opening is watching);
//!   2. the screen claims the lease (`ClaimTerminalControl`, steal=false);
//!   3. the screen types into the open stream, carrying the granted token.
//!
//! and the re-claim and steal-back variants of step 2 that `useTerminalControl` also performs.
//!
//! PRD: docs/ft/daemon/terminal-sessions.md § Terminal Control Ownership.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use futures_util::StreamExt;
use tddy_daemon_kernel::config::DaemonConfig;
use tddy_rpc::Request;
use tddy_session_lifecycle::claude_cli_session::CliSessionManager;
use tddy_session_lifecycle::connection_service::DaemonSessionHost;
use tddy_terminal_rpc::TerminalSessionServiceImpl;
use tddy_terminal_rpc_interface::proto::terminal_session::{
    ClaimTerminalControlRequest, ClaimTerminalControlResponse, SessionTerminalInput,
    SessionTerminalOutput, StreamReplayMode, TerminalSessionService as TerminalSessionServiceTrait,
};

const VALID_TOKEN: &str = "valid-token";
const SESSION_ID: &str = "holding-control-session";
const THE_SCREEN: &str = "screen-the-browser-tab-holds";
const ANOTHER_SCREEN: &str = "screen-held-by-another-tab";
/// Stub binary — /bin/cat stays alive reading PTY stdin for input tests.
const MAIN_STUB: &str = "/bin/cat";

/// How long a frame is given to arrive; the streams under test stay open, so absence is asserted
/// with the same bound as presence.
const RECV_TIMEOUT: Duration = Duration::from_millis(500);

// ---------------------------------------------------------------------------
// World
// ---------------------------------------------------------------------------

type SessionsBaseResolver = Arc<dyn Fn(&str) -> Option<PathBuf> + Send + Sync>;
type UserResolver = Arc<dyn Fn(&str) -> Option<String> + Send + Sync>;

fn test_config() -> (tempfile::TempDir, DaemonConfig) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("daemon.yaml");
    std::fs::write(&path, "").unwrap();
    std::fs::write(
        path.parent()
            .expect("a config directory")
            .join("users.yaml"),
        "- github_user: \"testuser\"\n  os_user: \"testuser\"\n",
    )
    .unwrap();
    let config = DaemonConfig::load_on(&tddy_fs_testing::DiskFs, &path).expect("config must parse");
    (dir, config)
}

/// The daemon's terminal coordinate over a live session: a main terminal running /bin/cat in a
/// worktree that stays alive for the world's lifetime.
struct World {
    service: tddy_terminal_rpc::TerminalSessionServiceImpl,
    _worktree: tempfile::TempDir,
    _config_dir: tempfile::TempDir,
    _sessions: tempfile::TempDir,
}

async fn a_world_with_a_running_main_terminal() -> World {
    let manager = Arc::new(
        CliSessionManager::new(tddy_fs_testing::disk_fs())
            .with_pty_spawner(tddy_pty_testing::a_pty_spawner()),
    );
    let worktree = tempfile::tempdir().unwrap();
    manager
        .start_with_options(
            SESSION_ID,
            worktree.path().to_path_buf(),
            "claude-opus-4-8",
            vec![MAIN_STUB.to_string()],
            "claude-cli",
            None,
            None,
            Vec::new(),
            Vec::new(),
            None,
        )
        .await
        .expect("main claude terminal must start");
    let (config_dir, config) = test_config();
    let sessions = tempfile::tempdir().unwrap();
    let tddy_data_dir = sessions.path().to_path_buf();
    let sessions_for_base = sessions.path().to_path_buf();
    let sessions_base: SessionsBaseResolver = Arc::new(move |_| Some(sessions_for_base.clone()));
    let user_resolver: UserResolver = Arc::new(|token| {
        if token == VALID_TOKEN {
            Some("testuser".to_string())
        } else {
            None
        }
    });
    let host = DaemonSessionHost::new(
        tddy_fs_testing::disk_fs(),
        config.clone(),
        sessions_base,
        tddy_data_dir,
        user_resolver,
        None,
        tddy_spawn::supervisor_client::SpawnBackendChoice::ForkedWorker,
        tddy_host_service_api::api::peer_routing::PeerRouting::local_only(&config),
        Arc::new(tddy_daemon_kernel::operator_channel::NoOperatorChannel),
        manager,
        tddy_session_lifecycle::test_util::builtin_coding_agents(&tddy_fs_testing::disk_fs()),
        tddy_session_lifecycle_testing::a_host_assembly(),
    )
    .with_harness_profiles(std::sync::Arc::new(
        tddy_discovery_api::api::harness_profile::DirectoryHarnessProfiles,
    ));
    let service = TerminalSessionServiceImpl::new(host.terminal_session_ports());
    World {
        service,
        _worktree: worktree,
        _config_dir: config_dir,
        _sessions: sessions,
    }
}

/// The web's opening message: a `SNAPSHOT` ask with no data and no token — the terminal stream
/// opens before the claim resolves, and opening is watching.
fn an_opening_frame(control_token: &str) -> SessionTerminalInput {
    SessionTerminalInput {
        session_token: VALID_TOKEN.to_string(),
        session_id: SESSION_ID.to_string(),
        data: Vec::new(),
        terminal_id: String::new(),
        control_token: control_token.to_string(),
        input_offset: 0,
        mode: StreamReplayMode::Snapshot as i32,
        from_offset: 0,
        initial_cols: 0,
        initial_rows: 0,
        request_snapshot: false,
    }
}

/// A keystroke chunk the way `GrpcSessionTerminal` sends one: data, the cumulative offset and the
/// lease token held at send time.
fn a_keystroke(control_token: &str, input_offset: u64, text: &[u8]) -> SessionTerminalInput {
    SessionTerminalInput {
        session_token: VALID_TOKEN.to_string(),
        session_id: SESSION_ID.to_string(),
        data: text.to_vec(),
        terminal_id: String::new(),
        control_token: control_token.to_string(),
        input_offset,
        mode: StreamReplayMode::Snapshot as i32,
        from_offset: 0,
        initial_cols: 0,
        initial_rows: 0,
        request_snapshot: false,
    }
}

/// One frame of an open terminal stream: what it renders, why it refused a chunk, or how the
/// stream failed.
#[derive(Debug)]
enum Frame {
    Rendered(SessionTerminalOutput),
    Refused { offset: u64, reason: String },
    Failed(String),
}

/// One open bidi terminal stream: the input half the screen types into and the output half it
/// renders. The sender is held by the caller so the stream stays open.
struct OpenTerminal {
    types: tokio::sync::mpsc::UnboundedSender<SessionTerminalInput>,
    frames: tokio::sync::mpsc::UnboundedReceiver<Frame>,
}

async fn the_screen_opens_its_terminal_stream(world: &World) -> OpenTerminal {
    let (types, chunks) = tokio::sync::mpsc::unbounded_channel();
    types
        .send(an_opening_frame(""))
        .expect("the stream's opening frame");
    let mut rx = world
        .service
        .stream_session_terminal_io(Request::direct(tddy_rpc::Streaming::new(
            tokio_stream::wrappers::UnboundedReceiverStream::new(chunks).map(Ok),
        )))
        .await
        .expect("opening a terminal is watching and needs no lease")
        .into_inner();
    let (frames_tx, frames_rx) = tokio::sync::mpsc::unbounded_channel();
    tokio::spawn(async move {
        while let Some(frame) = rx.next().await {
            let settled = match frame {
                Ok(output) if output.input_refusal.is_empty() => Frame::Rendered(output),
                Ok(output) => Frame::Refused {
                    offset: output.refused_input_offset,
                    reason: output.input_refusal,
                },
                Err(status) => Frame::Failed(status.message().to_string()),
            };
            if frames_tx.send(settled).is_err() {
                break;
            }
        }
    });
    let mut terminal = OpenTerminal {
        types,
        frames: frames_rx,
    };
    // The open answers with the screen snapshot first (that is what a SNAPSHOT open asks for);
    // everything after it is the stream's reaction to what the screen types.
    match tokio::time::timeout(RECV_TIMEOUT, terminal.frames.recv()).await {
        Ok(Some(Frame::Rendered(output))) => {
            assert!(output.snapshot, "the open's first frame is the snapshot");
        }
        Ok(Some(other)) => panic!("the open answered {other:?} before its snapshot"),
        Ok(None) => panic!("the stream ended at open"),
        Err(_) => panic!("the snapshot frame never arrived"),
    }
    terminal
}

impl OpenTerminal {
    /// Type one keystroke into the open stream.
    fn types(&self, chunk: SessionTerminalInput) {
        self.types
            .send(chunk)
            .expect("the stream's input half is open");
    }

    /// No refusal and no failure within the bound. Data frames (the PTY's echo, acks) are the
    /// stream working, not answers against the screen.
    async fn asserts_neither_refused_nor_failed(&mut self) {
        let deadline = tokio::time::Instant::now() + RECV_TIMEOUT;
        loop {
            match tokio::time::timeout_at(deadline, self.frames.recv()).await {
                Err(_) => return, // silent for the whole window: nothing refused, nothing failed
                Ok(Some(Frame::Rendered(_))) => continue,
                Ok(Some(Frame::Failed(reason))) => {
                    panic!("the stream failed while the screen held the lease: {reason}")
                }
                Ok(Some(frame)) => {
                    panic!("the stream answered a held screen's input with {frame:?}")
                }
                Ok(None) => panic!("the stream ended while the screen held the lease"),
            }
        }
    }

    /// The next frame within the bound, as a refusal.
    async fn expects_a_refusal(&mut self) -> (u64, String) {
        match tokio::time::timeout(RECV_TIMEOUT, self.frames.recv()).await {
            Ok(Some(Frame::Refused { offset, reason })) => (offset, reason),
            Ok(Some(other)) => panic!("expected a refusal frame, got {other:?}"),
            Ok(None) => panic!("the stream ended instead of answering a refusal"),
            Err(_) => panic!("no refusal frame arrived within {RECV_TIMEOUT:?}"),
        }
    }
}

/// The screen claims the lease through the RPC, as `useTerminalControl`'s auto-claim does.
async fn the_screen_claims_control(world: &World, steal: bool) -> String {
    let granted: ClaimTerminalControlResponse = world
        .service
        .claim_terminal_control(Request::direct(ClaimTerminalControlRequest {
            session_token: VALID_TOKEN.to_string(),
            session_id: SESSION_ID.to_string(),
            screen_id: THE_SCREEN.to_string(),
            steal,
        }))
        .await
        .expect("a screen may claim a session's lease")
        .into_inner();
    assert!(
        granted.granted,
        "the claim was denied: the lease is held by `{}`",
        granted.current_holder_screen_id
    );
    granted.control_token
}

// ---------------------------------------------------------------------------
// The reported sequence
// ---------------------------------------------------------------------------

/// The screen's stream opened before its claim resolved, the claim was then granted to THIS
/// screen, and its keystroke — carrying the granted token — is served.
#[tokio::test]
#[serial_test::serial]
async fn a_screen_types_into_its_open_stream_once_its_own_claim_is_granted() {
    // Given the session's terminal is running and the screen's stream is already open (tokenless —
    // it had not claimed yet)
    let world = a_world_with_a_running_main_terminal().await;
    let mut terminal = the_screen_opens_its_terminal_stream(&world).await;

    // When this screen claims the lease and then types with the granted token
    let token = the_screen_claims_control(&world, false).await;
    terminal.types(a_keystroke(&token, 1, b"hi"));

    // Then the stream neither refuses nor errors
    terminal.asserts_neither_refused_nor_failed().await;
}

/// Re-claiming (the auto-claim effect re-firing) never invalidates the token the screen already
/// holds: the same screen claims twice and types with the token either claim granted.
#[tokio::test]
#[serial_test::serial]
async fn reclaiming_by_the_same_screen_leaves_the_held_token_valid() {
    // Given the screen holds the lease
    let world = a_world_with_a_running_main_terminal().await;
    let token = the_screen_claims_control(&world, false).await;
    let mut terminal = the_screen_opens_its_terminal_stream(&world).await;

    // When the same screen claims again without stealing, then types with the first token
    let reclaimed = the_screen_claims_control(&world, false).await;
    terminal.types(a_keystroke(&token, 1, b"hi"));

    // Then the stream neither refuses nor errors — and the re-claim granted the same token
    assert_eq!(
        reclaimed, token,
        "the same screen's re-claim must grant the same token"
    );
    terminal.asserts_neither_refused_nor_failed().await;
}

/// A screen another tab displaced, which then steals control back, types again — and the token its
/// steal granted is the one its keystrokes carry.
#[tokio::test]
#[serial_test::serial]
async fn a_displaced_screen_typing_after_stealing_control_back_is_served() {
    // Given another screen took the lease this screen once held
    let world = a_world_with_a_running_main_terminal().await;
    let _displaced = the_screen_claims_control(&world, false).await;
    let stolen = world
        .service
        .claim_terminal_control(Request::direct(ClaimTerminalControlRequest {
            session_token: VALID_TOKEN.to_string(),
            session_id: SESSION_ID.to_string(),
            screen_id: ANOTHER_SCREEN.to_string(),
            steal: true,
        }))
        .await
        .expect("a steal claim is always granted")
        .into_inner();
    assert!(stolen.granted);
    let mut terminal = the_screen_opens_its_terminal_stream(&world).await;

    // When the displaced screen steals control back and types with the token its steal granted
    let token = the_screen_claims_control(&world, true).await;
    terminal.types(a_keystroke(&token, 1, b"hi"));

    // Then the stream neither refuses nor errors
    terminal.asserts_neither_refused_nor_failed().await;
}

/// A chunk queued while the screen was displaced is refused with the lease's reason; a keystroke
/// sent after the screen stole control back is served, so the refusal names only the stale chunk.
#[tokio::test]
#[serial_test::serial]
async fn a_stale_queued_chunk_is_refused_but_the_next_keystroke_after_reclaiming_is_served() {
    // Given the screen once held the lease, which another screen now holds
    let world = a_world_with_a_running_main_terminal().await;
    let stale_token = the_screen_claims_control(&world, false).await;
    let stolen = world
        .service
        .claim_terminal_control(Request::direct(ClaimTerminalControlRequest {
            session_token: VALID_TOKEN.to_string(),
            session_id: SESSION_ID.to_string(),
            screen_id: ANOTHER_SCREEN.to_string(),
            steal: true,
        }))
        .await
        .expect("a steal claim is always granted")
        .into_inner();
    assert!(stolen.granted);
    let mut terminal = the_screen_opens_its_terminal_stream(&world).await;

    // When the stale chunk is typed, then the screen steals control back and types again
    terminal.types(a_keystroke(&stale_token, 1, b"stale"));
    let (refused_offset, reason) = terminal.expects_a_refusal().await;
    assert_eq!(refused_offset, 1, "the refusal names the stale chunk");
    assert_eq!(
        reason, "terminal controlled by another screen",
        "the refusal states why the chunk was dropped"
    );
    let token = the_screen_claims_control(&world, true).await;
    terminal.types(a_keystroke(&token, 10, b"fresh"));

    // Then the fresh keystroke is served — the stream answers no refusal for it
    terminal.asserts_neither_refused_nor_failed().await;
}
