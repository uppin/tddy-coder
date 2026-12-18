//! Acceptance: short-lived `tddy-tools` CLI calls read a session's daemon-renewed token from
//! `TDDY_REMOTE_SESSION_TOKEN_FILE` so they stay authenticated past the immutable spawn-time
//! `TDDY_REMOTE_SESSION_TOKEN`'s 24 h TTL (`#orch-git-ssh 2/2`).

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use serial_test::serial;
use tddy_rpc::{Request, Response, Status, Streaming};
use tddy_service::proto::exec_tools::{
    ApprovalRequest, ApprovalResponse, ConversationWorktreeRequest, ConversationWorktreeResponse,
    ExecToolService, ExecToolServiceServer, ExecuteToolChunk, ExecuteToolRequest,
    ExecuteToolResponse, ListExecToolsRequest, ListExecToolsResponse, ListSessionToolCallsRequest,
    ListSessionToolCallsResponse,
};
use tddy_session_tool_client::dispatch_session_tool;
use tddy_session_tool_client::session_token::{
    resolve_current_session_token, SESSION_TOKEN_FILE_ENV,
};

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
    let socket_path = tddy_sandbox::SandboxSpec::short_ipc_socket_path(tag);
    let _ = std::fs::remove_file(&socket_path);
    let listener = tokio::net::UnixListener::bind(&socket_path).expect("bind the daemon socket");
    tokio::spawn(async move {
        while let Ok((stream, _)) = listener.accept().await {
            let daemon = Arc::clone(&daemon);
            tokio::spawn(async move {
                let (read_half, write_half) = tokio::io::split(stream);
                let (_client, endpoint) = tddy_stdio::StdioEndpoint::from_duplex(
                    read_half,
                    write_half,
                    ExecToolServiceServer::from_arc(daemon),
                    tddy_rpc::RequestTransport::UnixSocket,
                );
                endpoint.run().await;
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
