//! Acceptance: short-lived `tddy-tools` CLI calls read a session's daemon-renewed token from
//! `TDDY_REMOTE_SESSION_TOKEN_FILE` so they stay authenticated past the immutable spawn-time
//! `TDDY_REMOTE_SESSION_TOKEN`'s 24 h TTL (`#orch-git-ssh 2/2`).

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use serial_test::serial;
use tddy_rpc::{Request, Response, Status, Streaming};
use tddy_sandbox_api::api::SandboxSpec;
use tddy_service_interface::proto::exec_tools::{
    ApprovalRequest, ApprovalResponse, ConversationWorktreeRequest, ConversationWorktreeResponse,
    ExecToolService, ExecToolServiceServer, ExecuteToolChunk, ExecuteToolRequest,
    ExecuteToolResponse, ListExecToolsRequest, ListExecToolsResponse, ListSessionToolCallsRequest,
    ListSessionToolCallsResponse,
};
use tddy_session_tool_client::dispatch_session_tool;

use tddy_session_tool_client::session_token::{
    resolve_current_session_token, SESSION_TOKEN_FILE_ENV,
};

/// The per-user temp directory the tool-IPC socket lives under, canonicalized through the
/// filesystem port — [`SandboxSpec::short_ipc_socket_path`]'s lookup.
fn temp_dir_lookup() -> std::path::PathBuf {
    use tddy_fs_testing::Fs as _;
    let tmp = std::env::temp_dir();
    tddy_fs_testing::DiskFs.canonicalize(&tmp).unwrap_or(tmp)
}

const SESSION_ID: &str = "01a2783d-worker";
const EXPIRED_SPAWN_TOKEN: &str = "agent-token-spawn-expired";
const RENEWED_TOKEN_ON_DISK: &str = "agent-token-renewed-on-disk";

/// A scratch directory under `std::env::temp_dir()` removed on drop (keeps this crate free of
/// extra dev-dependencies).
struct TempTokenDir {
    path: PathBuf,
}

impl TempTokenDir {
    fn new(tag: &str) -> Self {
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        let path =
            std::env::temp_dir().join(format!("tddy-token-file-{tag}-{}-{n}", std::process::id()));
        std::fs::create_dir_all(&path).expect("create scratch token dir");
        Self { path }
    }

    fn write_token(&self, contents: &str) -> PathBuf {
        let file = self.path.join("agent-session-token");
        std::fs::write(&file, contents).expect("write token file");
        file
    }
}

impl Drop for TempTokenDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

/// Restores `SESSION_TOKEN_FILE_ENV` when dropped so serial tests never leak file paths.
struct TokenFileEnvGuard;

impl TokenFileEnvGuard {
    fn set(path: &Path) -> Self {
        std::env::set_var(SESSION_TOKEN_FILE_ENV, path);
        Self
    }
}

impl Drop for TokenFileEnvGuard {
    fn drop(&mut self) {
        std::env::remove_var(SESSION_TOKEN_FILE_ENV);
    }
}

/// A daemon on a real Unix socket that accepts only one current token (rejecting the retired spawn
/// token with `UNAUTHENTICATED`).
struct OneValidTokenDaemon {
    valid: Mutex<String>,
}

impl OneValidTokenDaemon {
    fn holding(token: &str) -> Self {
        Self {
            valid: Mutex::new(token.to_string()),
        }
    }
}

#[async_trait]
impl ExecToolService for OneValidTokenDaemon {
    type StreamExecuteToolStream = Streaming<ExecuteToolChunk>;

    async fn execute_tool(
        &self,
        request: Request<ExecuteToolRequest>,
    ) -> Result<Response<ExecuteToolResponse>, Status> {
        let req = request.into_inner();
        let valid = self.valid.lock().expect("valid token");
        if req.session_token != *valid {
            return Err(Status::unauthenticated("the session token has expired"));
        }
        Ok(Response::new(ExecuteToolResponse {
            result_json: r#"{"content":"ok"}"#.to_string(),
            ..Default::default()
        }))
    }

    async fn stream_execute_tool(
        &self,
        _request: Request<ExecuteToolRequest>,
    ) -> Result<Response<Self::StreamExecuteToolStream>, Status> {
        Err(Status::unimplemented("not served by this fixture"))
    }

    async fn list_exec_tools(
        &self,
        _request: Request<ListExecToolsRequest>,
    ) -> Result<Response<ListExecToolsResponse>, Status> {
        Err(Status::unimplemented("not served by this fixture"))
    }

    async fn list_session_tool_calls(
        &self,
        _request: Request<ListSessionToolCallsRequest>,
    ) -> Result<Response<ListSessionToolCallsResponse>, Status> {
        Err(Status::unimplemented("not served by this fixture"))
    }

    async fn conversation_worktree(
        &self,
        _request: Request<ConversationWorktreeRequest>,
    ) -> Result<Response<ConversationWorktreeResponse>, Status> {
        Err(Status::unimplemented("not served by this fixture"))
    }

    async fn request_approval(
        &self,
        _request: Request<ApprovalRequest>,
    ) -> Result<Response<ApprovalResponse>, Status> {
        Err(Status::unimplemented("not served by this fixture"))
    }
}

fn a_daemon_socket(tag: &str, daemon: Arc<OneValidTokenDaemon>) -> PathBuf {
    let socket_path = SandboxSpec::short_ipc_socket_path(temp_dir_lookup, tag);
    let _ = std::fs::remove_file(&socket_path);
    let listener = tokio::net::UnixListener::bind(&socket_path).expect("bind the daemon socket");
    tokio::spawn(async move {
        while let Ok((stream, _)) = listener.accept().await {
            let daemon = Arc::clone(&daemon);
            tokio::spawn(async move {
                let (read_half, write_half) = tokio::io::split(stream);
                let connection = tddy_stdio_testing::framing().open(
                    Box::new(read_half),
                    Box::new(write_half),
                    std::sync::Arc::new(ExecToolServiceServer::from_arc(daemon)),
                    tddy_rpc::RequestTransport::UnixSocket,
                );
                connection.run.await;
            });
        }
    });
    socket_path
}

fn an_agent_with_expired_spawn_env(socket: &Path, spawn_token: &str) {
    for key in [
        "TDDY_SANDBOX_TOOL_IPC",
        "TDDY_REMOTE_DAEMON_URL",
        "TDDY_REMOTE_LIVEKIT_URL",
        "TDDY_REMOTE_LIVEKIT_ROOM",
        "TDDY_REMOTE_LIVEKIT_TOKEN",
        "TDDY_REMOTE_SERVER_IDENTITY",
        SESSION_TOKEN_FILE_ENV,
    ] {
        std::env::remove_var(key);
    }
    std::env::set_var("TDDY_REMOTE_SESSION_ID", SESSION_ID);
    std::env::set_var("TDDY_REMOTE_SESSION_TOKEN", spawn_token);
    std::env::set_var("TDDY_REMOTE_DAEMON_INSTANCE_ID", "LT-agent-host");
    std::env::set_var("TDDY_REMOTE_DAEMON_SOCKET", socket);
}

#[tokio::test]
#[serial]
async fn a_tool_call_reads_the_renewed_token_from_the_token_file_past_the_spawn_tokens_expiry() {
    let _ = tddy_session_tool_client::install_stdio_framing(tddy_stdio_testing::framing());
    // Given a daemon that has retired the spawn token and now accepts only the renewed token
    let daemon = Arc::new(OneValidTokenDaemon::holding(RENEWED_TOKEN_ON_DISK));
    let socket = a_daemon_socket("token-file-renewed", Arc::clone(&daemon));
    let scratch = TempTokenDir::new("dispatch");
    let token_file = scratch.write_token(&format!("{RENEWED_TOKEN_ON_DISK}\n"));
    an_agent_with_expired_spawn_env(&socket, EXPIRED_SPAWN_TOKEN);
    let _token_file_guard = TokenFileEnvGuard::set(&token_file);

    // When a fresh tool call runs with the expired spawn env var still in place
    let answer = dispatch_session_tool("Read", serde_json::json!({"path": "README.md"})).await;

    // Then the call picks up the renewed token from TDDY_REMOTE_SESSION_TOKEN_FILE and succeeds
    assert_eq!(answer, r#"{"content":"ok"}"#);
}

#[test]
fn a_fresher_token_in_the_file_beats_an_older_in_memory_or_env_token() {
    let _ = tddy_session_tool_client::install_stdio_framing(tddy_stdio_testing::framing());
    // Given a daemon-maintained token file holding a newer token than both memory and spawn env
    let scratch = TempTokenDir::new("priority");
    let token_file = scratch.write_token(RENEWED_TOKEN_ON_DISK);
    let file_path_str = token_file.to_string_lossy().into_owned();
    let lookup = |name: &str| match name {
        key if key == SESSION_TOKEN_FILE_ENV => Some(file_path_str.clone()),
        "TDDY_REMOTE_SESSION_TOKEN" => Some(EXPIRED_SPAWN_TOKEN.to_string()),
        _ => None,
    };

    // When the current session token is resolved
    let resolved = resolve_current_session_token(&lookup, Some("older-in-memory-token"));

    // Then the daemon-maintained token file wins over the older in-memory and spawn-env tokens
    assert_eq!(resolved, RENEWED_TOKEN_ON_DISK);
}

/// Real signed agent tokens issued `issued_ago` ago and valid for `ttl`, so their expiries differ.
fn an_agent_token(issued_ago: std::time::Duration, ttl: std::time::Duration) -> String {
    use tddy_github_session_token::GitHubUser;
    use tddy_github_session_token::{Ed25519SigningKey, SessionTokenSigner};
    let signer = SessionTokenSigner::new(Ed25519SigningKey::from_bytes(&[7u8; 32]));
    let operator = GitHubUser {
        id: 7,
        login: "mantas".to_string(),
        avatar_url: String::new(),
        name: "Mantas".to_string(),
    };
    signer.mint_agent_with_issued_at(
        &operator,
        std::time::SystemTime::now() - issued_ago,
        ttl,
        SESSION_ID,
    )
}

const HOUR: std::time::Duration = std::time::Duration::from_secs(3600);

/// Resolves with a token file holding `file` (when given), and `env` as the spawn token.
fn resolved_with(file: Option<&str>, in_memory: Option<&str>, env: &str) -> String {
    let scratch = TempTokenDir::new("expiry");
    let file_path = file.map(|contents| scratch.write_token(contents));
    let lookup = |name: &str| match name {
        key if key == SESSION_TOKEN_FILE_ENV => file_path
            .as_ref()
            .map(|path| path.to_string_lossy().into_owned()),
        "TDDY_REMOTE_SESSION_TOKEN" => Some(env.to_string()),
        _ => None,
    };
    resolve_current_session_token(&lookup, in_memory)
}

#[test]
fn an_in_memory_token_that_expires_later_than_the_file_token_wins() {
    let _ = tddy_session_tool_client::install_stdio_framing(tddy_stdio_testing::framing());
    // Given a file token with one hour left and an in-memory token with a day left
    let on_disk = an_agent_token(std::time::Duration::ZERO, HOUR);
    let in_memory = an_agent_token(std::time::Duration::ZERO, 24 * HOUR);

    // When the current token is resolved
    let resolved = resolved_with(Some(&on_disk), Some(&in_memory), EXPIRED_SPAWN_TOKEN);

    // Then the later-expiring in-memory token is carried
    assert_eq!(resolved, in_memory);
}

#[test]
fn a_file_token_that_expires_later_than_the_in_memory_token_wins() {
    let _ = tddy_session_tool_client::install_stdio_framing(tddy_stdio_testing::framing());
    // Given a file token with a day left and an in-memory token with one hour left
    let on_disk = an_agent_token(std::time::Duration::ZERO, 24 * HOUR);
    let in_memory = an_agent_token(std::time::Duration::ZERO, HOUR);

    // When the current token is resolved
    let resolved = resolved_with(Some(&on_disk), Some(&in_memory), EXPIRED_SPAWN_TOKEN);

    // Then the file token is carried
    assert_eq!(resolved, on_disk);
}

#[test]
fn an_expired_file_token_loses_to_a_valid_in_memory_token() {
    let _ = tddy_session_tool_client::install_stdio_framing(tddy_stdio_testing::framing());
    // Given a file token that expired an hour ago and a valid in-memory token
    let on_disk = an_agent_token(25 * HOUR, 24 * HOUR);
    let in_memory = an_agent_token(std::time::Duration::ZERO, 24 * HOUR);

    // When the current token is resolved
    let resolved = resolved_with(Some(&on_disk), Some(&in_memory), EXPIRED_SPAWN_TOKEN);

    // Then the valid in-memory token is carried
    assert_eq!(resolved, in_memory);
}

#[test]
fn without_a_token_file_the_in_memory_token_then_the_spawn_env_token_is_carried() {
    let _ = tddy_session_tool_client::install_stdio_framing(tddy_stdio_testing::framing());
    // Given no token file variable
    // When an in-memory renewed token exists
    let with_memory = resolved_with(None, Some("renewed-in-memory"), EXPIRED_SPAWN_TOKEN);
    // And when none does
    let without_memory = resolved_with(None, None, EXPIRED_SPAWN_TOKEN);

    // Then the in-memory token wins, and otherwise the spawn env token is carried
    assert_eq!(
        (with_memory.as_str(), without_memory.as_str()),
        ("renewed-in-memory", EXPIRED_SPAWN_TOKEN)
    );
}
