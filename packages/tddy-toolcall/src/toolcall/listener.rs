//! Unix domain socket listener for tddy-tools relay, served over `tddy-rpc`/`tddy-stdio` framing.

use super::build::BuildListQuery;
use super::{
    build_executor, store_submit_result, transition_handler, ApproveRequestWire, AskRequestWire,
    BuildListRequestWire, BuildOptions, BuildRequestWire, GithubTokenRequestWire,
    InvokeActionRequestWire, ListActionsRequestWire, SubmitRequestWire, ToolCallRequest,
    ToolCallResponse, TransitionRelayOutcome, TransitionRequestWire,
};
use crate::session_actions::{
    classify_session_actions_exit_code, derive_repo_key, invoke_action_core,
    list_action_summaries_on, repo_actions_root, DiscoveryQuery,
};
use crate::toolcall::conversation_wire::ConversationStartRequestWire;
use crate::toolcall::conversation_wire::SpawnConversationRequestWire;
use crate::toolcall::conversation_wire::StartConversationRequestWire;
use crate::toolcall::ssh_key::SshKeyRequest;
use async_trait::async_trait;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use tddy_fs_contract::Fs;
use tddy_rpc::{RpcMessage, RpcResult, RpcService, Status};
use tokio::net::UnixListener;

/// RPC service name this listener hosts over `tddy-stdio` — used only for logging/error context;
/// a single connection only ever hosts this one service.
const TOOLCALL_SERVICE_NAME: &str = "tddy.toolcall.ToolcallService";

/// Per-session capability to spawn a brand-new interactive conversation on a fresh worktree.
///
/// It takes a free-form `prompt` (plus an optional `branch` and `base_ref`) and materializes a new
/// coding session tagged with the calling session as its orchestrator. Bound per instance on a
/// managed session's listener (e.g. grill-me). `spawn_conversation` returns the new child session
/// id, or an error message surfaced verbatim to the agent.
#[async_trait]
pub trait ConversationSpawnHandler: Send + Sync {
    async fn spawn_conversation(
        &self,
        prompt: &str,
        branch: Option<&str>,
        base_ref: Option<&str>,
    ) -> Result<String, String>;

    /// Start a session of any type, on any eligible host, from `StartSession`'s own arguments
    /// (`args_json`, the `tddy_tool_engine::start_session_args::StartSessionArgs` shape), linked to
    /// the calling session as its orchestrator. Returns the start's handle as JSON
    /// (`{start_id, task_id, daemon_instance_id}`) once it is under way (`#start-parity` 9/9).
    ///
    /// A handler that cannot start conversations refuses, naming that.
    async fn start_conversation(&self, args_json: &str) -> Result<String, String> {
        let _ = args_json;
        Err(UNIVERSAL_START_UNSUPPORTED.to_string())
    }

    /// The start ledger's record of `start_id`, as JSON.
    async fn conversation_start_status(&self, start_id: &str) -> Result<String, String> {
        let _ = start_id;
        Err(UNIVERSAL_START_UNSUPPORTED.to_string())
    }

    /// Cancel `start_id` on whichever host runs it.
    async fn cancel_conversation_start(&self, start_id: &str) -> Result<(), String> {
        let _ = start_id;
        Err(UNIVERSAL_START_UNSUPPORTED.to_string())
    }
}

/// The refusal of a [`ConversationSpawnHandler`] that does not implement the universal start.
const UNIVERSAL_START_UNSUPPORTED: &str =
    "this session's conversation handler does not start conversations through the universal start";

/// A handler's JSON answer as the wire response, or its refusal.
fn json_answer(answer: Result<String, String>) -> ToolCallResponse {
    match answer.and_then(|json| {
        serde_json::from_str(&json).map_err(|e| format!("the answer is not JSON: {e}"))
    }) {
        Ok(value) => ToolCallResponse::ConversationStartJson { value },
        Err(message) => ToolCallResponse::Error { message },
    }
}

/// Per-session capability to hand the agent the GitHub token of the account its project acts as.
///
/// Bound per instance on a managed session's listener, so a call is unambiguously that session's:
/// the socket is the identity. The token is resolved **per call** and goes back over the socket only
/// — never into an environment variable or a file. `github_token` returns the token, or the reason
/// there is none, surfaced verbatim to the agent (no account assigned, account unknown on this
/// host, …). There is no environment fallback behind it.
#[async_trait]
pub trait GithubCredentialHandler: Send + Sync {
    async fn github_token(&self) -> Result<String, String>;
}

/// The log file and the filesystem it is appended to, once [`set_toolcall_log_dir`] named them.
static TOOLCALL_LOG: Mutex<Option<(Arc<dyn Fs>, PathBuf)>> = Mutex::new(None);

fn toolcall_log(msg: &str) {
    let (fs, path) = match TOOLCALL_LOG.lock().ok().and_then(|g| g.clone()) {
        Some(target) => target,
        None => return,
    };
    let now = chrono::Local::now().format("%H:%M:%S%.3f");
    let line = format!("{} {}\n", now, msg);
    let _ = fs.append(&path, line.as_bytes());
}

/// Set the log file path for toolcall debug logging.
pub fn set_toolcall_log_dir(fs: Arc<dyn Fs>, log_dir: &std::path::Path) {
    let _ = fs.create_dir_all(log_dir);
    let path = log_dir.join("toolcall.log");
    if let Ok(mut guard) = TOOLCALL_LOG.lock() {
        *guard = Some((fs, path));
    }
}

/// Start the tool call listener. Returns (socket_path, receiver).
/// Caller must pass socket_path via TDDY_SOCKET to the agent subprocess.
/// The listener task runs until the process exits.
///
/// `session_dir` and `repo_root` are used to handle `list-actions` and `invoke-action` requests
/// directly in the listener (without involving the presenter) so they work for any session,
/// including remote (`claude-cli`) sessions where the listener runs co-located with the worktree.
#[cfg(unix)]
pub fn start_toolcall_listener(
    fs: Arc<dyn Fs>,
    session_dir: Option<PathBuf>,
    repo_root: Option<PathBuf>,
    tddy_data_dir: PathBuf,
) -> Result<
    (
        std::path::PathBuf,
        std::sync::mpsc::Receiver<ToolCallRequest>,
    ),
    std::io::Error,
> {
    start_toolcall_listener_with_conversation_handler(
        fs,
        session_dir,
        repo_root,
        tddy_data_dir,
        None,
    )
}

/// The per-instance handlers a self-hosted toolcall listener binds onto every connection.
#[derive(Clone, Default)]
pub struct ListenerHandlers {
    /// Answers `spawn-conversation`; absent, the verb is rejected.
    pub conversation_spawn: Option<Arc<dyn ConversationSpawnHandler>>,
    /// Answers `github-token`; absent, the verb is refused — there is no environment fallback.
    pub github_credential: Option<Arc<dyn GithubCredentialHandler>>,
    /// Answers `ssh-key` (`#key-unlock` 4/7); absent, the verb is refused and the agent's ssh does
    /// not run.
    pub ssh_key: Option<Arc<dyn crate::toolcall::ssh_key::SshKeyHandler>>,
}

/// Like [`start_toolcall_listener`], but binds a per-instance [`ConversationSpawnHandler`] onto
/// every accepted connection's [`ToolcallRpcService`]. This is how a session that hosts its **own**
/// toolcall socket (a `tddy-coder --daemon` process) makes `spawn-conversation` work: the plain
/// 3-arg listener always builds the service with no handler, so `SpawnConversation` is rejected.
/// A coder-run grill-me session passes a handler here that relays the spawn back to the daemon.
#[cfg(unix)]
pub fn start_toolcall_listener_with_conversation_handler(
    fs: Arc<dyn Fs>,
    session_dir: Option<PathBuf>,
    repo_root: Option<PathBuf>,
    tddy_data_dir: PathBuf,
    conversation_spawn_handler: Option<Arc<dyn ConversationSpawnHandler>>,
) -> Result<
    (
        std::path::PathBuf,
        std::sync::mpsc::Receiver<ToolCallRequest>,
    ),
    std::io::Error,
> {
    start_toolcall_listener_with_handlers(
        fs,
        session_dir,
        repo_root,
        tddy_data_dir,
        ListenerHandlers {
            conversation_spawn: conversation_spawn_handler,
            github_credential: None,
            ssh_key: None,
        },
    )
}

/// Like [`start_toolcall_listener_with_conversation_handler`], binding every per-instance handler
/// in [`ListenerHandlers`] — including the [`GithubCredentialHandler`] that makes the agent's
/// `github-token` request answerable from a process that holds no credential itself.
#[cfg(unix)]
pub fn start_toolcall_listener_with_handlers(
    fs: Arc<dyn Fs>,
    session_dir: Option<PathBuf>,
    repo_root: Option<PathBuf>,
    tddy_data_dir: PathBuf,
    handlers: ListenerHandlers,
) -> Result<
    (
        std::path::PathBuf,
        std::sync::mpsc::Receiver<ToolCallRequest>,
    ),
    std::io::Error,
> {
    let framing = crate::toolcall::stdio_framing().map_err(std::io::Error::other)?;
    let dir = std::env::temp_dir();
    let socket_path = dir.join(format!("tddy-toolcall-{}.sock", std::process::id()));
    let _ = fs.remove_file(&socket_path);

    let (tx, rx) = std::sync::mpsc::sync_channel(32);
    let (path_tx, path_rx) = std::sync::mpsc::sync_channel(1);
    let socket_path_cleanup = socket_path.clone();
    let session_dir = Arc::new(session_dir);
    let repo_root = Arc::new(repo_root);
    let tddy_data_dir = Arc::new(tddy_data_dir);
    let handlers = Arc::new(handlers);

    std::thread::spawn(move || {
        let rt = tokio::runtime::Runtime::new().expect("tokio runtime");
        rt.block_on(async {
            let listener = UnixListener::bind(&socket_path_cleanup).expect("bind socket");
            path_tx.send(socket_path_cleanup.clone()).ok();
            accept_loop(
                Arc::clone(&fs),
                listener,
                tx,
                session_dir,
                repo_root,
                tddy_data_dir,
                handlers,
                framing,
            )
            .await;
        });
        let _ = fs.remove_file(&socket_path_cleanup);
    });

    let socket_path = path_rx
        .recv()
        .map_err(|_| std::io::Error::other("listener thread exited before bind"))?;

    Ok((socket_path, rx))
}

#[cfg(not(unix))]
pub fn start_toolcall_listener(
    _fs: Arc<dyn Fs>,
    _session_dir: Option<PathBuf>,
    _repo_root: Option<PathBuf>,
    _tddy_data_dir: PathBuf,
) -> Result<
    (
        std::path::PathBuf,
        std::sync::mpsc::Receiver<ToolCallRequest>,
    ),
    std::io::Error,
> {
    Err(std::io::Error::new(
        std::io::ErrorKind::Unsupported,
        "Unix socket not available on this platform",
    ))
}

async fn accept_loop(
    fs: Arc<dyn Fs>,
    listener: UnixListener,
    tx: std::sync::mpsc::SyncSender<ToolCallRequest>,
    session_dir: Arc<Option<PathBuf>>,
    repo_root: Arc<Option<PathBuf>>,
    tddy_data_dir: Arc<PathBuf>,
    handlers: Arc<ListenerHandlers>,
    framing: tddy_stdio_contract::Framing,
) {
    loop {
        let (stream, _) = match listener.accept().await {
            Ok(s) => s,
            Err(_) => break,
        };
        let service = ToolcallRpcService::new(
            Arc::clone(&fs),
            tx.clone(),
            Arc::clone(&session_dir),
            Arc::clone(&repo_root),
            Arc::clone(&tddy_data_dir),
        )
        .with_conversation_spawn_handler(handlers.conversation_spawn.clone())
        .with_github_credential_handler(handlers.github_credential.clone())
        .with_ssh_key_handler(handlers.ssh_key.clone());
        let (reader, writer) = stream.into_split();
        let connection = framing.open(
            Box::new(reader),
            Box::new(writer),
            Arc::new(service),
            tddy_rpc::RequestTransport::UnixSocket,
        );
        tokio::spawn(connection.run);
    }
}

/// Serves the toolcall relay's request/response verbs (`Submit`/`Ask`/`Approve`/`ListActions`/
/// `InvokeAction`/`Build`/`BuildList`) over `tddy-rpc`, one instance per accepted connection. The
/// wire *payloads* are unchanged JSON (the same `*Wire` structs and [`ToolCallResponse`] shapes
/// the old newline-delimited protocol used) — only the framing/dispatch that carries them changed,
/// from a raw JSON line to a `tddy-rpc` unary call keyed by RPC method name.
pub struct ToolcallRpcService {
    /// The filesystem the action verbs read the session and repository through.
    fs: Arc<dyn Fs>,
    tx: std::sync::mpsc::SyncSender<ToolCallRequest>,
    session_dir: Arc<Option<PathBuf>>,
    repo_root: Arc<Option<PathBuf>>,
    tddy_data_dir: Arc<PathBuf>,
    /// Per-instance `transition` handler. When set, it takes precedence over the process-global
    /// registry — this is how a daemon serving many concurrent sessions routes each session's
    /// `transition` to that session's own `WorkflowController` instead of a single shared handler.
    transition_handler: Option<Arc<dyn crate::toolcall::TransitionHandler>>,
    /// Per-instance `spawn-conversation` handler. Present only on a managed session's listener
    /// (e.g. grill-me).
    conversation_spawn_handler: Option<Arc<dyn ConversationSpawnHandler>>,
    /// Per-instance `github-token` handler. Present only where the session's project account can
    /// be resolved.
    github_credential_handler: Option<Arc<dyn GithubCredentialHandler>>,
    /// Per-instance `ssh-key` handler. Present only where the session's host can settle the
    /// agent's key (`#key-unlock` 4/7).
    ssh_key_handler: Option<Arc<dyn crate::toolcall::ssh_key::SshKeyHandler>>,
}

impl ToolcallRpcService {
    pub fn new(
        fs: Arc<dyn Fs>,
        tx: std::sync::mpsc::SyncSender<ToolCallRequest>,
        session_dir: Arc<Option<PathBuf>>,
        repo_root: Arc<Option<PathBuf>>,
        tddy_data_dir: Arc<PathBuf>,
    ) -> Self {
        Self::with_transition_handler(fs, tx, session_dir, repo_root, tddy_data_dir, None)
    }

    /// Like [`Self::new`], but binds a per-instance `transition` handler that takes precedence over
    /// the process-global registry (see [`crate::toolcall::transition_handler`]).
    pub fn with_transition_handler(
        fs: Arc<dyn Fs>,
        tx: std::sync::mpsc::SyncSender<ToolCallRequest>,
        session_dir: Arc<Option<PathBuf>>,
        repo_root: Arc<Option<PathBuf>>,
        tddy_data_dir: Arc<PathBuf>,
        transition_handler: Option<Arc<dyn crate::toolcall::TransitionHandler>>,
    ) -> Self {
        Self {
            fs,
            tx,
            session_dir,
            repo_root,
            tddy_data_dir,
            transition_handler,
            conversation_spawn_handler: None,
            github_credential_handler: None,
            ssh_key_handler: None,
        }
    }

    /// Bind a per-instance `spawn-conversation` handler (builder-style; keeps existing
    /// constructors intact).
    pub fn with_conversation_spawn_handler(
        mut self,
        conversation_spawn_handler: Option<Arc<dyn ConversationSpawnHandler>>,
    ) -> Self {
        self.conversation_spawn_handler = conversation_spawn_handler;
        self
    }

    /// Bind a per-instance `github-token` handler (builder-style).
    pub fn with_github_credential_handler(
        mut self,
        github_credential_handler: Option<Arc<dyn GithubCredentialHandler>>,
    ) -> Self {
        self.github_credential_handler = github_credential_handler;
        self
    }

    /// Bind a per-instance `ssh-key` handler (builder-style).
    pub fn with_ssh_key_handler(
        mut self,
        ssh_key_handler: Option<Arc<dyn crate::toolcall::ssh_key::SshKeyHandler>>,
    ) -> Self {
        self.ssh_key_handler = ssh_key_handler;
        self
    }

    async fn dispatch(&self, method: &str, payload: &[u8]) -> Result<ToolCallResponse, Status> {
        if !matches!(
            method,
            "Submit"
                | "ListActions"
                | "InvokeAction"
                | "Build"
                | "BuildList"
                | "Ask"
                | "Approve"
                | "Transition"
                | "SpawnConversation"
                | "StartConversation"
                | "ConversationStartStatus"
                | "ConversationStartCancel"
                | "GithubToken"
                | "SshKey"
        ) {
            toolcall_log(&format!("[error] unknown method: {}", method));
            return Err(Status::not_found(format!(
                "unknown toolcall method: {TOOLCALL_SERVICE_NAME}/{method}"
            )));
        }

        let request: serde_json::Value = serde_json::from_slice(payload)
            .map_err(|e| Status::invalid_argument(format!("invalid JSON: {e}")))?;

        match method {
            "Submit" => self.handle_submit(request),
            "ListActions" => self.handle_list_actions(request).await,
            "InvokeAction" => self.handle_invoke_action(request).await,
            "Build" => Ok(handle_build_request("build", request).await),
            "BuildList" => Ok(handle_build_request("build-list", request).await),
            "Ask" => self.handle_ask(request).await,
            "Approve" => self.handle_approve(request).await,
            "Transition" => self.handle_transition(request),
            "SpawnConversation" => self.handle_spawn_conversation(request).await,
            "StartConversation" => self.handle_start_conversation(request).await,
            "ConversationStartStatus" => self.handle_conversation_start_status(request).await,
            "ConversationStartCancel" => self.handle_conversation_start_cancel(request).await,
            "GithubToken" => self.handle_github_token(request).await,
            "SshKey" => self.handle_ssh_key(request).await,
            _ => unreachable!("checked above"),
        }
    }

    /// transition: handled directly in the listener (self-contained; no presenter round-trip
    /// needed). The per-instance [`Self::transition_handler`] takes precedence — for a daemon that
    /// serves many sessions, each session's listener carries its own `WorkflowController`. When no
    /// per-instance handler is bound, it falls back to the process-global
    /// [`crate::toolcall::transition_handler`] registered by the in-process agent-driven runner.
    /// Subagent calls carry `parent_tool_use_id`, making them provisional.
    fn handle_transition(&self, request: serde_json::Value) -> Result<ToolCallResponse, Status> {
        let wire: TransitionRequestWire = serde_json::from_value(request)
            .map_err(|e| Status::invalid_argument(format!("invalid transition request: {e}")))?;
        let provisional = wire.is_provisional();
        toolcall_log(&format!(
            "[transition] to={} provisional={}",
            wire.to, provisional
        ));
        let Some(handler) = self.transition_handler.clone().or_else(transition_handler) else {
            return Ok(ToolCallResponse::TransitionRejected {
                reason: "no active workflow controller; `transition` is only available in \
                         agent-driven sessions"
                    .to_string(),
            });
        };
        Ok(match handler.handle_transition(&wire.to, provisional) {
            TransitionRelayOutcome::Committed { instructions } => {
                ToolCallResponse::TransitionOk { instructions }
            }
            TransitionRelayOutcome::Provisional { to } => {
                ToolCallResponse::TransitionProvisional { to }
            }
            TransitionRelayOutcome::Rejected { reason } => {
                ToolCallResponse::TransitionRejected { reason }
            }
        })
    }

    /// spawn-conversation: materialize a free-form prompt into a brand-new interactive conversation
    /// on a fresh worktree via the per-instance [`ConversationSpawnHandler`]. Only bound on a
    /// managed session's listener (e.g. grill-me); without a handler the verb is rejected rather
    /// than silently no-op'ing.
    async fn handle_spawn_conversation(
        &self,
        request: serde_json::Value,
    ) -> Result<ToolCallResponse, Status> {
        let wire: SpawnConversationRequestWire = serde_json::from_value(request).map_err(|e| {
            Status::invalid_argument(format!("invalid spawn-conversation request: {e}"))
        })?;
        toolcall_log(&format!(
            "[spawn-conversation] prompt_len={} branch={:?} base_ref={:?}",
            wire.prompt.len(),
            wire.branch,
            wire.base_ref
        ));
        let Some(handler) = self.conversation_spawn_handler.clone() else {
            return Ok(ToolCallResponse::Error {
                message: "spawn_conversation is only available in a managed session".to_string(),
            });
        };
        Ok(
            match handler
                .spawn_conversation(
                    &wire.prompt,
                    wire.branch.as_deref(),
                    wire.base_ref.as_deref(),
                )
                .await
            {
                Ok(session_id) => ToolCallResponse::SpawnConversationOk { session_id },
                Err(message) => ToolCallResponse::Error { message },
            },
        )
    }

    /// start-conversation: start a session of any type, on any eligible host, from `StartSession`'s
    /// own arguments, linked to this session, through the per-instance [`ConversationSpawnHandler`].
    /// Answers with the start's handle.
    async fn handle_start_conversation(
        &self,
        request: serde_json::Value,
    ) -> Result<ToolCallResponse, Status> {
        let wire: StartConversationRequestWire = serde_json::from_value(request).map_err(|e| {
            Status::invalid_argument(format!("invalid start-conversation request: {e}"))
        })?;
        toolcall_log("[start-conversation]");
        let Some(handler) = self.conversation_spawn_handler.clone() else {
            return Ok(Self::spawn_only_in_a_managed_session());
        };
        Ok(json_answer(
            handler.start_conversation(&wire.args.to_string()).await,
        ))
    }

    /// conversation-start-status: the start ledger's record of a conversation's start.
    async fn handle_conversation_start_status(
        &self,
        request: serde_json::Value,
    ) -> Result<ToolCallResponse, Status> {
        let wire: ConversationStartRequestWire = serde_json::from_value(request).map_err(|e| {
            Status::invalid_argument(format!("invalid conversation-start-status request: {e}"))
        })?;
        toolcall_log(&format!(
            "[conversation-start-status] start_id={}",
            wire.start_id
        ));
        let Some(handler) = self.conversation_spawn_handler.clone() else {
            return Ok(Self::spawn_only_in_a_managed_session());
        };
        Ok(json_answer(
            handler.conversation_start_status(&wire.start_id).await,
        ))
    }

    /// conversation-start-cancel: stop a conversation's start on whichever host runs it.
    async fn handle_conversation_start_cancel(
        &self,
        request: serde_json::Value,
    ) -> Result<ToolCallResponse, Status> {
        let wire: ConversationStartRequestWire = serde_json::from_value(request).map_err(|e| {
            Status::invalid_argument(format!("invalid conversation-start-cancel request: {e}"))
        })?;
        toolcall_log(&format!(
            "[conversation-start-cancel] start_id={}",
            wire.start_id
        ));
        let Some(handler) = self.conversation_spawn_handler.clone() else {
            return Ok(Self::spawn_only_in_a_managed_session());
        };
        Ok(
            match handler.cancel_conversation_start(&wire.start_id).await {
                Ok(()) => ToolCallResponse::ConversationStartJson {
                    value: serde_json::json!({ "start_id": wire.start_id, "cancel_requested": true }),
                },
                Err(message) => ToolCallResponse::Error { message },
            },
        )
    }

    fn spawn_only_in_a_managed_session() -> ToolCallResponse {
        ToolCallResponse::Error {
            message: "spawn_conversation is only available in a managed session".to_string(),
        }
    }

    /// github-token: the token of the account this session's project acts as, resolved by the
    /// per-instance [`GithubCredentialHandler`] at call time. Without a handler the verb is
    /// refused — there is nothing to fall back to, by design.
    async fn handle_github_token(
        &self,
        request: serde_json::Value,
    ) -> Result<ToolCallResponse, Status> {
        let _: GithubTokenRequestWire = serde_json::from_value(request)
            .map_err(|e| Status::invalid_argument(format!("invalid github-token request: {e}")))?;
        toolcall_log("[github-token]");
        let Some(handler) = self.github_credential_handler.clone() else {
            return Ok(ToolCallResponse::Error {
                message: "no GitHub account can be resolved for this session: its listener has no \
                          credential handler"
                    .to_string(),
            });
        };
        Ok(match handler.github_token().await {
            Ok(token) => ToolCallResponse::GithubTokenOk {
                token: token.into(),
            },
            Err(message) => ToolCallResponse::Error { message },
        })
    }

    /// ssh-key: make the key for a destination usable for this session's agent, by the
    /// per-instance [`crate::toolcall::ssh_key::SshKeyHandler`] asking the session's owner
    /// (`#key-unlock` 4/7). Without a handler the verb is refused — there is no session to ask,
    /// so ssh must not run.
    async fn handle_ssh_key(&self, request: serde_json::Value) -> Result<ToolCallResponse, Status> {
        let request: SshKeyRequest = serde_json::from_value(request)
            .map_err(|e| Status::invalid_argument(format!("invalid ssh-key request: {e}")))?;
        toolcall_log(&format!("[ssh-key] host={}", request.host));
        let Some(handler) = self.ssh_key_handler.clone() else {
            return Ok(ToolCallResponse::Error {
                message: "no SSH key can be unlocked for this session: its listener has no \
                          ssh-key handler"
                    .to_string(),
            });
        };
        let answer = handler.ssh_key(request).await;
        Ok(ToolCallResponse::SshKeyOk { answer })
    }

    fn handle_submit(&self, request: serde_json::Value) -> Result<ToolCallResponse, Status> {
        let wire: SubmitRequestWire = serde_json::from_value(request)
            .map_err(|e| Status::invalid_argument(format!("invalid submit request: {}", e)))?;
        toolcall_log(&format!(
            "[submit] goal={} data_len={}",
            wire.goal,
            wire.data.to_string().len()
        ));
        let json_str =
            serde_json::to_string(&wire.data).map_err(|e| Status::internal(e.to_string()))?;
        store_submit_result(&wire.goal, &json_str);
        let response = ToolCallResponse::SubmitOk {
            goal: wire.goal.clone(),
        };
        let tool_request = ToolCallRequest::SubmitActivity {
            goal: wire.goal,
            data: wire.data,
        };
        match self.tx.try_send(tool_request) {
            Ok(()) => {}
            Err(std::sync::mpsc::TrySendError::Full(_)) => {
                toolcall_log(
                    "[warn] presenter queue full after submit; result stored, activity log may be delayed",
                );
            }
            Err(std::sync::mpsc::TrySendError::Disconnected(_)) => {
                toolcall_log(
                    "[warn] presenter channel closed after submit; result stored, activity log skipped",
                );
            }
        }
        Ok(response)
    }

    /// list-actions: handled directly in the listener (self-contained FS op, no presenter needed).
    async fn handle_list_actions(
        &self,
        request: serde_json::Value,
    ) -> Result<ToolCallResponse, Status> {
        let wire: ListActionsRequestWire = serde_json::from_value(request).map_err(|e| {
            Status::invalid_argument(format!("invalid list-actions request: {}", e))
        })?;
        toolcall_log(&format!(
            "[list-actions] path_prefix={:?} query={:?} limit={:?} offset={:?}",
            wire.path_prefix, wire.query, wire.limit, wire.offset
        ));

        let sd = (*self.session_dir).clone();
        let rr = (*self.repo_root).clone();
        let dd = Arc::clone(&self.tddy_data_dir);
        let fs = Arc::clone(&self.fs);

        let discovery_query = DiscoveryQuery {
            path_prefix: wire.path_prefix,
            query: wire.query,
            limit: wire.limit,
            offset: wire.offset.unwrap_or(0),
        };

        let result = tokio::task::spawn_blocking(move || {
            // Compute the per-repo store root (if we have a repo root).
            let store_root: Option<PathBuf> = rr.as_ref().map(|r| {
                let canon = fs.canonicalize(r).unwrap_or_else(|_| r.clone());
                let key = derive_repo_key(&canon);
                repo_actions_root(&dd, &key)
            });

            list_action_summaries_on(&*fs, sd.as_deref(), rr.as_deref(), &dd, &discovery_query)
                .map(|result| (result, store_root))
        })
        .await;

        Ok(match result {
            Ok(Ok((list_result, _store_root))) => {
                let actions_json = serde_json::to_value(&list_result.actions)
                    .unwrap_or(serde_json::Value::Array(vec![]));
                ToolCallResponse::ActionsList {
                    actions: actions_json,
                    total: list_result.total,
                }
            }
            Ok(Err(e)) => {
                toolcall_log(&format!("[list-actions] error: {}", e));
                ToolCallResponse::Error {
                    message: e.to_string(),
                }
            }
            Err(e) => {
                toolcall_log(&format!("[list-actions] task panic: {}", e));
                ToolCallResponse::Error {
                    message: format!("list-actions task failed: {}", e),
                }
            }
        })
    }

    /// invoke-action: handled directly in the listener (subprocess op, no presenter needed).
    async fn handle_invoke_action(
        &self,
        request: serde_json::Value,
    ) -> Result<ToolCallResponse, Status> {
        let wire: InvokeActionRequestWire = serde_json::from_value(request).map_err(|e| {
            Status::invalid_argument(format!("invalid invoke-action request: {}", e))
        })?;
        toolcall_log(&format!(
            "[invoke-action] action={} data_len={}",
            wire.action,
            wire.data.len()
        ));

        let sd = (*self.session_dir).clone();
        let rr = (*self.repo_root).clone();
        let dd = Arc::clone(&self.tddy_data_dir);
        let fs = Arc::clone(&self.fs);

        let result = tokio::task::spawn_blocking(move || {
            let store_root: Option<PathBuf> = rr.as_ref().map(|r| {
                let canon = fs.canonicalize(r).unwrap_or_else(|_| r.clone());
                let key = derive_repo_key(&canon);
                repo_actions_root(&dd, &key)
            });

            invoke_action_core(
                &*fs,
                sd.as_deref(),
                store_root.as_deref(),
                rr.as_deref(),
                &wire.action,
                &wire.data,
            )
        })
        .await;

        Ok(match result {
            Ok(Ok(record)) => ToolCallResponse::ActionInvokeOk { record },
            Ok(Err(e)) => {
                toolcall_log(&format!("[invoke-action] error: {}", e));
                ToolCallResponse::ActionInvokeError {
                    exit_code: classify_session_actions_exit_code(&e),
                    message: e.to_string(),
                }
            }
            Err(e) => {
                toolcall_log(&format!("[invoke-action] task panic: {}", e));
                ToolCallResponse::ActionInvokeError {
                    exit_code: 1,
                    message: format!("invoke-action task failed: {}", e),
                }
            }
        })
    }

    async fn handle_ask(&self, request: serde_json::Value) -> Result<ToolCallResponse, Status> {
        let wire: AskRequestWire = serde_json::from_value(request)
            .map_err(|e| Status::invalid_argument(format!("invalid ask request: {}", e)))?;
        toolcall_log(&format!(
            "[ask] {} question(s): {}",
            wire.questions.len(),
            wire.questions
                .iter()
                .map(|q| q.question.chars().take(80).collect::<String>())
                .collect::<Vec<_>>()
                .join(" | ")
        ));
        let (response_tx, response_rx) = tokio::sync::oneshot::channel();
        let tool_request = ToolCallRequest::Ask {
            questions: wire.questions,
            response_tx,
        };
        self.await_presenter_response(tool_request, response_rx)
            .await
    }

    async fn handle_approve(&self, request: serde_json::Value) -> Result<ToolCallResponse, Status> {
        let wire: ApproveRequestWire = serde_json::from_value(request)
            .map_err(|e| Status::invalid_argument(format!("invalid approve request: {}", e)))?;
        toolcall_log(&format!(
            "[approve] tool={} input_len={}",
            wire.tool_name,
            wire.input.to_string().len()
        ));
        let (response_tx, response_rx) = tokio::sync::oneshot::channel();
        let tool_request = ToolCallRequest::Approve {
            tool_name: wire.tool_name,
            input: wire.input,
            response_tx,
        };
        self.await_presenter_response(tool_request, response_rx)
            .await
    }

    /// `ask`/`approve` block until the presenter responds via the oneshot channel carried on
    /// `tool_request` — see this module's doc comment.
    async fn await_presenter_response(
        &self,
        tool_request: ToolCallRequest,
        response_rx: tokio::sync::oneshot::Receiver<ToolCallResponse>,
    ) -> Result<ToolCallResponse, Status> {
        self.tx
            .send(tool_request)
            .map_err(|_| Status::internal("channel closed"))?;
        toolcall_log("[wait] waiting for presenter response...");

        Ok(response_rx
            .await
            .unwrap_or_else(|_| ToolCallResponse::Error {
                message: "response channel dropped".to_string(),
            }))
    }
}

#[async_trait]
impl RpcService for ToolcallRpcService {
    async fn handle_rpc(&self, _service: &str, method: &str, message: &RpcMessage) -> RpcResult {
        toolcall_log(&format!("[recv] {method}"));
        let result = match self.dispatch(method, &message.payload).await {
            Ok(response) => {
                let response_line = response.to_json_line();
                toolcall_log(&format!("[send] {}", response.loggable_line()));
                Ok(response_line.into_bytes())
            }
            Err(status) => Err(status),
        };
        RpcResult::Unary(result)
    }
}

/// Serve a `build-list` / `build` request via the registered [`BuildExecutor`].
/// Returns a descriptive error when no executor has been registered.
async fn handle_build_request(req_type: &str, request: serde_json::Value) -> ToolCallResponse {
    let Some(executor) = build_executor() else {
        return ToolCallResponse::Error {
            message: "build support not enabled".to_string(),
        };
    };

    let is_list = req_type == "build-list";
    let result = tokio::task::spawn_blocking(move || {
        if is_list {
            let wire: BuildListRequestWire = serde_json::from_value(request)
                .map_err(|e| format!("invalid build-list request: {}", e))?;
            executor.build_list(
                std::path::Path::new(&wire.repo_dir),
                &BuildListQuery {
                    query: wire.query,
                    limit: wire.limit,
                    offset: wire.offset.unwrap_or(0),
                },
            )
        } else {
            let wire: BuildRequestWire = serde_json::from_value(request)
                .map_err(|e| format!("invalid build request: {}", e))?;
            executor.build(
                std::path::Path::new(&wire.repo_dir),
                &wire.target,
                &BuildOptions {
                    no_cache: wire.no_cache,
                    dry_run: wire.dry_run,
                },
            )
        }
    })
    .await;

    match result {
        Ok(Ok(value)) => ToolCallResponse::BuildJson { value },
        Ok(Err(message)) => ToolCallResponse::Error { message },
        Err(e) => ToolCallResponse::Error {
            message: format!("build task failed: {}", e),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use tddy_rpc::{RpcMessage, RpcResult, RpcService};

    /// A toolcall RPC service with nobody draining its request channel — enough for `submit`
    /// (acknowledged on the wire immediately, per this module's own doc comment) and the
    /// listener-local verbs (`list-actions`), which never touch the channel at all. Scoped to a
    /// real (empty) repo root — `list_action_summaries_on` errors when given neither a session dir
    /// nor a repo root to look in at all.
    fn a_toolcall_service() -> (
        ToolcallRpcService,
        std::sync::mpsc::Receiver<ToolCallRequest>,
        tempfile::TempDir,
    ) {
        let (tx, rx) = std::sync::mpsc::sync_channel(32);
        let repo_root = tempfile::tempdir().unwrap();
        let tddy_data_dir = std::env::temp_dir().join(format!(
            "tddy-toolcall-rpc-service-test-{}",
            std::process::id()
        ));
        let service = ToolcallRpcService::new(
            tddy_fs_testing::disk_fs(),
            tx,
            Arc::new(None),
            Arc::new(Some(repo_root.path().to_path_buf())),
            Arc::new(tddy_data_dir),
        );
        (service, rx, repo_root)
    }

    /// **toolcall_rpc_service_dispatches_submit_immediately_without_a_presenter**: a `Submit`
    /// call is acknowledged with the submitted goal even though nothing is draining the
    /// service's `ToolCallRequest` channel — matching the existing `submit` behavior
    /// (`submit_relay_no_poll.rs`), now over `tddy-rpc` framing instead of a raw JSON line.
    #[tokio::test]
    async fn toolcall_rpc_service_dispatches_submit_immediately_without_a_presenter() {
        // Given a toolcall RPC service with nobody draining its request channel
        let (service, _rx, _repo_root) = a_toolcall_service();
        let request = RpcMessage::new(
            serde_json::to_vec(&json!({
                "type": "submit",
                "goal": "plan",
                "data": {"prd": "# minimal"},
            }))
            .unwrap(),
            tddy_rpc::RequestMetadata::over(tddy_rpc::RequestTransport::Direct),
        );

        // When dispatching a Submit call
        let result = service
            .handle_rpc("tddy.toolcall.ToolcallService", "Submit", &request)
            .await;

        // Then it is acknowledged immediately with the submitted goal
        let RpcResult::Unary(Ok(bytes)) = result else {
            panic!("expected a successful unary Submit response");
        };
        let response: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(response["status"], "ok");
        assert_eq!(response["goal"], "plan");
    }

    /// **toolcall_rpc_service_dispatches_list_actions_directly_without_a_presenter**: a
    /// `ListActions` call against an empty repo (no actions defined) returns zero actions — the
    /// listener-local verbs never touch the presenter/request channel.
    #[tokio::test]
    async fn toolcall_rpc_service_dispatches_list_actions_directly_without_a_presenter() {
        // Given a toolcall RPC service
        let (service, _rx, _repo_root) = a_toolcall_service();
        let request = RpcMessage::new(
            serde_json::to_vec(&json!({"type": "list-actions"})).unwrap(),
            tddy_rpc::RequestMetadata::over(tddy_rpc::RequestTransport::Direct),
        );

        // When dispatching a ListActions call
        let result = service
            .handle_rpc("tddy.toolcall.ToolcallService", "ListActions", &request)
            .await;

        // Then the (nonexistent) repo yields zero actions
        let RpcResult::Unary(Ok(bytes)) = result else {
            panic!("expected a successful unary ListActions response");
        };
        let response: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(response["status"], "ok");
        assert_eq!(response["total"], 0);
    }

    /// A `transition` request with no registered handler is rejected (not a hard error) so the
    /// agent gets an actionable message; with a handler registered it routes through and derives
    /// `provisional` from `parent_tool_use_id`. One test to avoid racing the process-global
    /// registry across parallel tests.
    #[tokio::test]
    async fn toolcall_rpc_service_dispatches_transition_via_registered_handler() {
        use crate::toolcall::{
            clear_transition_handler, register_transition_handler, TransitionHandler,
            TransitionRelayOutcome,
        };

        struct FakeHandler;
        impl TransitionHandler for FakeHandler {
            fn handle_transition(&self, to: &str, provisional: bool) -> TransitionRelayOutcome {
                if provisional {
                    TransitionRelayOutcome::Provisional { to: to.to_string() }
                } else {
                    TransitionRelayOutcome::Committed {
                        instructions: format!("do {to}"),
                    }
                }
            }
        }

        let (service, _rx, _repo_root) = a_toolcall_service();

        // No handler registered yet → rejected with an actionable reason.
        clear_transition_handler();
        let req = RpcMessage::new(
            serde_json::to_vec(&json!({"type":"transition","to":"plan"})).unwrap(),
            tddy_rpc::RequestMetadata::over(tddy_rpc::RequestTransport::Direct),
        );
        let RpcResult::Unary(Ok(bytes)) = service
            .handle_rpc("tddy.toolcall.ToolcallService", "Transition", &req)
            .await
        else {
            panic!("expected unary response");
        };
        let v: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(v["status"], "rejected");

        // Orchestrator transition (no parent_tool_use_id) → committed with instructions.
        register_transition_handler(Arc::new(FakeHandler));
        let req = RpcMessage::new(
            serde_json::to_vec(&json!({"type":"transition","to":"plan"})).unwrap(),
            tddy_rpc::RequestMetadata::over(tddy_rpc::RequestTransport::Direct),
        );
        let RpcResult::Unary(Ok(bytes)) = service
            .handle_rpc("tddy.toolcall.ToolcallService", "Transition", &req)
            .await
        else {
            panic!("expected unary response");
        };
        let v: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(v["status"], "ok");
        assert_eq!(v["instructions"], "do plan");

        // Subagent transition (parent_tool_use_id present) → provisional.
        let req = RpcMessage::new(
            serde_json::to_vec(
                &json!({"type":"transition","to":"red","parent_tool_use_id":"toolu_123"}),
            )
            .unwrap(),
            tddy_rpc::RequestMetadata::over(tddy_rpc::RequestTransport::Direct),
        );
        let RpcResult::Unary(Ok(bytes)) = service
            .handle_rpc("tddy.toolcall.ToolcallService", "Transition", &req)
            .await
        else {
            panic!("expected unary response");
        };
        let v: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(v["status"], "ok");
        assert_eq!(v["provisional"], true);
        assert_eq!(v["to"], "red");

        clear_transition_handler();
    }

    /// A per-instance transition handler on the service is used instead of the process-global
    /// registry — the seam that lets each concurrent daemon session route `transition` to its own
    /// `WorkflowController` rather than a single shared handler. This test deliberately never touches
    /// the process-global registry: `handle_transition` short-circuits on the per-instance handler
    /// (`self.transition_handler…or_else(global)`), so the global is never consulted here and there
    /// is no race with the sibling test that owns the global registry.
    #[tokio::test]
    async fn transition_routes_to_the_per_instance_handler() {
        use crate::toolcall::{TransitionHandler, TransitionRelayOutcome};

        /// Answers with its own label so the test can tell the per-instance handler was invoked.
        struct Labelled(&'static str);
        impl TransitionHandler for Labelled {
            fn handle_transition(&self, to: &str, _provisional: bool) -> TransitionRelayOutcome {
                TransitionRelayOutcome::Committed {
                    instructions: format!("{}:{to}", self.0),
                }
            }
        }

        // Given a service constructed with a per-instance handler via `with_transition_handler`.
        let (tx, _rx) = std::sync::mpsc::sync_channel(32);
        let repo_root = tempfile::tempdir().unwrap();
        let tddy_data_dir =
            std::env::temp_dir().join(format!("tddy-per-instance-handler-{}", std::process::id()));
        let service = ToolcallRpcService::with_transition_handler(
            tddy_fs_testing::disk_fs(),
            tx,
            Arc::new(None),
            Arc::new(Some(repo_root.path().to_path_buf())),
            Arc::new(tddy_data_dir),
            Some(Arc::new(Labelled("per-instance")) as Arc<dyn TransitionHandler>),
        );

        // When dispatching a transition
        let req = RpcMessage::new(
            serde_json::to_vec(&json!({"type":"transition","to":"plan"})).unwrap(),
            tddy_rpc::RequestMetadata::over(tddy_rpc::RequestTransport::Direct),
        );
        let RpcResult::Unary(Ok(bytes)) = service
            .handle_rpc("tddy.toolcall.ToolcallService", "Transition", &req)
            .await
        else {
            panic!("expected unary response");
        };

        // Then the per-instance handler answered.
        let v: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(v["status"], "ok");
        assert_eq!(
            v["instructions"], "per-instance:plan",
            "the per-instance handler must be used"
        );
    }

    /// **toolcall_rpc_service_returns_an_error_for_an_unknown_method**: an unrecognized method
    /// name reports an error rather than silently no-op'ing — mirroring the old protocol's
    /// `unknown request type` handling (see `handle_connection`'s final `else` branch above).
    #[tokio::test]
    async fn toolcall_rpc_service_returns_an_error_for_an_unknown_method() {
        // Given a toolcall RPC service
        let (service, _rx, _repo_root) = a_toolcall_service();
        let request = RpcMessage::new(
            Vec::new(),
            tddy_rpc::RequestMetadata::over(tddy_rpc::RequestTransport::Direct),
        );

        // When dispatching an unrecognized method
        let result = service
            .handle_rpc("tddy.toolcall.ToolcallService", "DoesNotExist", &request)
            .await;

        // Then it reports an error naming the unknown method, rather than silently no-op'ing
        let RpcResult::Unary(Err(status)) = result else {
            panic!("expected a unary error for an unknown method");
        };
        assert!(
            status.message().contains("DoesNotExist"),
            "expected the error to name the unknown method, got: {}",
            status.message()
        );
    }

    /// A `spawn-conversation` request routes through the per-instance [`ConversationSpawnHandler`]
    /// and returns the new child session id, for any managed session that binds one (e.g. grill-me).
    #[tokio::test]
    async fn toolcall_rpc_service_dispatches_spawn_conversation_via_a_bound_handler() {
        /// Answers with a fixed child id so the test can tell the bound handler was invoked.
        struct FakeConversationSpawn;
        #[async_trait]
        impl ConversationSpawnHandler for FakeConversationSpawn {
            async fn spawn_conversation(
                &self,
                prompt: &str,
                _branch: Option<&str>,
                _base_ref: Option<&str>,
            ) -> Result<String, String> {
                assert_eq!(prompt, "Implement plans/foo.md");
                Ok("child-session-123".to_string())
            }
        }

        // Given a toolcall service with a bound conversation-spawn handler
        let (service, _rx, _repo_root) = a_toolcall_service();
        let service =
            service.with_conversation_spawn_handler(Some(Arc::new(FakeConversationSpawn)));
        let req = RpcMessage::new(
            serde_json::to_vec(
                &json!({"type":"spawn-conversation","prompt":"Implement plans/foo.md"}),
            )
            .unwrap(),
            tddy_rpc::RequestMetadata::over(tddy_rpc::RequestTransport::Direct),
        );

        // When dispatching a SpawnConversation call
        let result = service
            .handle_rpc("tddy.toolcall.ToolcallService", "SpawnConversation", &req)
            .await;

        // Then the new child session id is returned
        let RpcResult::Unary(Ok(bytes)) = result else {
            panic!("expected a successful unary SpawnConversation response");
        };
        let v: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(v["status"], "ok");
        assert_eq!(v["session_id"], "child-session-123");
    }

    /// The three universal-start requests reach the bound handler with their arguments and answer
    /// with its JSON: the handle of a start, a start's record, and the cancel's acknowledgement.
    #[tokio::test]
    async fn conversation_start_requests_reach_the_bound_handler_and_answer_its_json() {
        /// Echoes what it was asked, so the test can tell each request reached its own method.
        struct EchoingStarts;
        #[async_trait]
        impl ConversationSpawnHandler for EchoingStarts {
            async fn spawn_conversation(
                &self,
                _prompt: &str,
                _branch: Option<&str>,
                _base_ref: Option<&str>,
            ) -> Result<String, String> {
                Err("not used".to_string())
            }
            async fn start_conversation(&self, args_json: &str) -> Result<String, String> {
                let args: serde_json::Value = serde_json::from_str(args_json).unwrap();
                Ok(json!({ "start_id": "s-1", "session_type": args["session_type"] }).to_string())
            }
            async fn conversation_start_status(&self, start_id: &str) -> Result<String, String> {
                Ok(json!({ "start_id": start_id, "state": "running" }).to_string())
            }
            async fn cancel_conversation_start(&self, start_id: &str) -> Result<(), String> {
                (start_id == "s-1")
                    .then_some(())
                    .ok_or_else(|| format!("no start {start_id}"))
            }
        }
        async fn answer(
            service: &ToolcallRpcService,
            method: &str,
            request: serde_json::Value,
        ) -> serde_json::Value {
            let req = RpcMessage::new(
                serde_json::to_vec(&request).unwrap(),
                tddy_rpc::RequestMetadata::over(tddy_rpc::RequestTransport::Direct),
            );
            let RpcResult::Unary(Ok(bytes)) = service
                .handle_rpc("tddy.toolcall.ToolcallService", method, &req)
                .await
            else {
                panic!("expected a unary {method} response");
            };
            serde_json::from_slice(&bytes).unwrap()
        }

        // Given a service with a bound handler
        let (service, _rx, _repo_root) = a_toolcall_service();
        let service = service.with_conversation_spawn_handler(Some(Arc::new(EchoingStarts)));

        // When each request is dispatched
        let started = answer(
            &service,
            "StartConversation",
            json!({"type":"start-conversation","args":{"session_type":"workspace"}}),
        )
        .await;
        let status = answer(
            &service,
            "ConversationStartStatus",
            json!({"type":"conversation-start-status","start_id":"s-1"}),
        )
        .await;
        let cancelled = answer(
            &service,
            "ConversationStartCancel",
            json!({"type":"conversation-start-cancel","start_id":"s-1"}),
        )
        .await;
        let refused = answer(
            &service,
            "ConversationStartCancel",
            json!({"type":"conversation-start-cancel","start_id":"s-2"}),
        )
        .await;

        // Then each answers the handler's JSON, and a refusal is the handler's own words
        assert_eq!(started["start_id"], "s-1");
        assert_eq!(started["session_type"], "workspace");
        assert_eq!(status["state"], "running");
        assert_eq!(cancelled["cancel_requested"], true);
        assert_eq!(refused["status"], "error");
        assert_eq!(refused["message"], "no start s-2");
    }

    /// Without a bound handler, `spawn-conversation` is refused with an actionable message rather
    /// than silently succeeding.
    #[tokio::test]
    async fn spawn_conversation_is_rejected_when_no_handler_is_bound() {
        // Given a toolcall service with no conversation-spawn handler bound
        let (service, _rx, _repo_root) = a_toolcall_service();
        let req = RpcMessage::new(
            serde_json::to_vec(&json!({"type":"spawn-conversation","prompt":"anything"})).unwrap(),
            tddy_rpc::RequestMetadata::over(tddy_rpc::RequestTransport::Direct),
        );

        // When dispatching a SpawnConversation call
        let RpcResult::Unary(Ok(bytes)) = service
            .handle_rpc("tddy.toolcall.ToolcallService", "SpawnConversation", &req)
            .await
        else {
            panic!("expected a unary response");
        };

        // Then it is refused with an error carrying a message, not an `ok` status
        let v: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(v["status"], "error");
        assert!(
            !v["message"].as_str().unwrap_or_default().is_empty(),
            "expected an actionable rejection message, got: {v}"
        );
    }

    /// A listener started via [`start_toolcall_listener_with_conversation_handler`] binds the
    /// handler onto every accepted connection, so a `spawn-conversation` sent over the real socket
    /// reaches it — proving the coder-run path (its own toolcall socket) can now spawn, unlike the
    /// plain 3-arg listener which always rejects for lack of a handler.
    #[cfg(unix)]
    #[tokio::test]
    async fn start_toolcall_listener_with_handler_routes_spawn_conversation_over_the_socket() {
        /// Answers with a fixed child id so the test can tell the injected handler was reached.
        struct FakeConversationSpawn;
        #[async_trait]
        impl ConversationSpawnHandler for FakeConversationSpawn {
            async fn spawn_conversation(
                &self,
                prompt: &str,
                _branch: Option<&str>,
                _base_ref: Option<&str>,
            ) -> Result<String, String> {
                assert_eq!(prompt, "Implement plans/foo.md");
                Ok("child-from-listener".to_string())
            }
        }

        // Given a listener that owns its own socket and was started with a bound handler
        let _ = crate::toolcall::install_stdio_framing(tddy_stdio_testing::framing());
        let (socket_path, _rx) = start_toolcall_listener_with_conversation_handler(
            tddy_fs_testing::disk_fs(),
            None,
            None,
            std::env::temp_dir(),
            Some(Arc::new(FakeConversationSpawn)),
        )
        .expect("start listener");

        // When a client connects to that socket and dispatches a SpawnConversation
        let stream = tokio::net::UnixStream::connect(&socket_path)
            .await
            .expect("connect socket");
        let (read_half, write_half) = tokio::io::split(stream);
        // The client end hosts a throwaway service — it never receives inbound requests here.
        let (client_service, _crx, _crepo) = a_toolcall_service();
        let tddy_stdio_contract::StdioConnection { client, run, .. } =
            tddy_stdio_testing::framing().open(
                Box::new(read_half),
                Box::new(write_half),
                Arc::new(client_service),
                tddy_rpc::RequestTransport::UnixSocket,
            );
        tokio::spawn(run);

        let payload = serde_json::to_vec(
            &json!({"type":"spawn-conversation","prompt":"Implement plans/foo.md"}),
        )
        .unwrap();
        let bytes = client
            .call_unary(
                "tddy.toolcall.ToolcallService",
                "SpawnConversation",
                payload,
            )
            .await
            .expect("call_unary");

        // Then the injected handler's child session id comes back over the wire
        let v: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(v["status"], "ok");
        assert_eq!(v["session_id"], "child-from-listener");
    }
    /// A handler that answers `github-token` with a fixed outcome.
    struct FixedGithubCredential(Result<String, String>);

    #[async_trait]
    impl GithubCredentialHandler for FixedGithubCredential {
        async fn github_token(&self) -> Result<String, String> {
            self.0.clone()
        }
    }

    async fn github_token_response(service: &ToolcallRpcService) -> serde_json::Value {
        let request = RpcMessage::new(
            serde_json::to_vec(&json!({"type":"github-token"})).unwrap(),
            tddy_rpc::RequestMetadata::over(tddy_rpc::RequestTransport::Direct),
        );
        let RpcResult::Unary(Ok(bytes)) = service
            .handle_rpc("tddy.toolcall.ToolcallService", "GithubToken", &request)
            .await
        else {
            panic!("expected a unary response");
        };
        serde_json::from_slice(&bytes).unwrap()
    }

    /// A `github-token` request routes through the per-instance [`GithubCredentialHandler`] and
    /// carries the token it resolved.
    #[tokio::test]
    async fn github_token_is_returned_by_a_bound_handler() {
        // Given a toolcall service whose session resolves to a token
        let (service, _rx, _repo_root) = a_toolcall_service();
        let service = service.with_github_credential_handler(Some(Arc::new(
            FixedGithubCredential(Ok("ghp_assigned".to_string())),
        )));

        // When the agent asks for its GitHub token
        let response = github_token_response(&service).await;

        // Then the resolved token comes back
        assert_eq!(response["status"], "ok");
        assert_eq!(response["token"], "ghp_assigned");
    }

    /// A refusal reaches the agent as an error carrying the handler's own words.
    #[tokio::test]
    async fn a_refused_github_token_reaches_the_client_as_an_error_with_the_reason() {
        // Given a session whose project assigns no account
        let (service, _rx, _repo_root) = a_toolcall_service();
        let service =
            service.with_github_credential_handler(Some(Arc::new(FixedGithubCredential(Err(
                "this project has no github account assigned".to_string(),
            )))));

        // When the agent asks for its GitHub token
        let response = github_token_response(&service).await;

        // Then it is an error naming the reason, with no token
        assert_eq!(response["status"], "error");
        assert_eq!(
            response["message"],
            "this project has no github account assigned"
        );
        assert!(response.get("token").is_none());
    }

    /// Without a bound handler the verb is refused rather than answered with a blank token.
    #[tokio::test]
    async fn github_token_is_refused_when_no_handler_is_bound() {
        // Given a toolcall service with no credential handler
        let (service, _rx, _repo_root) = a_toolcall_service();

        // When the agent asks for its GitHub token
        let response = github_token_response(&service).await;

        // Then it is an error with a message
        assert_eq!(response["status"], "error");
        assert!(!response["message"].as_str().unwrap_or_default().is_empty());
    }

    /// The token is never written to the toolcall log nor shown by a response's `Debug`.
    #[tokio::test]
    async fn the_github_token_is_not_logged_or_debug_printed() {
        // Given a log directory and a session that resolves to a token
        let log_dir = tempfile::tempdir().unwrap();
        set_toolcall_log_dir(tddy_fs_testing::disk_fs(), log_dir.path());
        let (service, _rx, _repo_root) = a_toolcall_service();
        let service = service.with_github_credential_handler(Some(Arc::new(
            FixedGithubCredential(Ok("ghp_must_not_leak".to_string())),
        )));

        // When the token is delivered
        let response = github_token_response(&service).await;
        assert_eq!(response["token"], "ghp_must_not_leak");

        // Then neither the log nor a Debug rendering of the response holds it
        let log = std::fs::read_to_string(log_dir.path().join("toolcall.log")).unwrap_or_default();
        assert!(!log.contains("ghp_must_not_leak"), "log leaked: {log}");
        let debug = format!(
            "{:?}",
            ToolCallResponse::GithubTokenOk {
                token: "ghp_must_not_leak".into()
            }
        );
        assert!(
            !debug.contains("ghp_must_not_leak"),
            "debug leaked: {debug}"
        );
    }
}
