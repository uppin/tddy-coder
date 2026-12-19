//! Daemon-side renewal of active local CLI sessions' agent tokens on disk (`#orch-git-ssh 2/2`).
//!
//! Short-lived `tddy-tools` CLI subcommands (`send`, `monitor`, `call-tool`, `list-tools`) run in
//! fresh child processes that inherit the immutable spawn-time `TDDY_REMOTE_SESSION_TOKEN`. Once a
//! session runs past the 24 h `AGENT_TOKEN_TTL`, those calls fail `UNAUTHENTICATED` even when
//! `tddy-tools --mcp` renewed a copy in its own memory — and unmanaged workers do not run
//! `tddy-tools --mcp` at all.
//!
//! This module writes each local CLI session's minted agent token atomically (`0600`) to
//! `<session_dir>/agent-session-token`, renews it periodically before `RENEWAL_MARGIN` (6 h) via
//! [`tddy_daemon_auth::SessionTokens::renew_agent`], and stops cleanly when the session ends or
//! renewal is refused. Expired tokens are never revived, and `hook_token` never mints tokens.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use async_trait::async_trait;
use tddy_cli_sessions::cli_session_manager::ExitHook;
use tddy_daemon_auth::SessionTokens;
use tddy_github::SessionTokenVerifier;
use tddy_rpc::Status;
use tddy_task::{
    CancellationToken, TaskBody, TaskContext, TaskFilter, TaskRegistry, TaskSpec, TaskState,
    TaskStatus,
};

/// The file inside a session's own directory (`<session_dir>/agent-session-token`) that holds the
/// session's current agent token, rewritten atomically (`0600`) on start, periodic renewal, and
/// resume.
pub const SESSION_TOKEN_FILE_NAME: &str = "agent-session-token";

/// Owner-only permissions for the persisted agent session token file.
pub const SESSION_TOKEN_FILE_MODE: u32 = 0o600;

/// Where `session_dir`'s persisted agent token lives.
#[must_use]
pub fn session_token_file_path(session_dir: &Path) -> PathBuf {
    session_dir.join(SESSION_TOKEN_FILE_NAME)
}

/// Write `token` atomically (`0600`) to `<session_dir>/agent-session-token`, returning the path.
pub fn write_session_token_file(
    fs: &dyn tddy_fs::Fs,
    session_dir: &Path,
    token: &str,
) -> Result<PathBuf, Status> {
    let path = session_token_file_path(session_dir);
    fs.create_dir_all(session_dir).map_err(|e| {
        Status::internal(format!(
            "create session directory {}: {e}",
            session_dir.display()
        ))
    })?;
    fs.write_atomic(&path, token.as_bytes(), Some(SESSION_TOKEN_FILE_MODE))
        .map_err(|e| {
            Status::internal(format!("write session token file {}: {e}", path.display()))
        })?;
    Ok(path)
}

/// What one daemon-side renewal check did for an active session's token file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TokenRenewalStepOutcome {
    /// The token still has more than the renewal margin left; nothing was rewritten.
    NotDue,
    /// The daemon renewed the token and atomically replaced the file on disk.
    Renewed { token: String, expires_at_unix: u64 },
    /// Renewal was refused (e.g., token already expired or wrong session); the task must stop.
    Refused(String),
}

/// Run one renewal check at `now_unix`: when `current_token` has at most `margin` left before its
/// expiry, renew it through [`SessionTokens::renew_agent`] and atomically rewrite `token_file`.
/// An expired token is refused and never revived.
pub fn run_agent_token_renewal_step(
    fs: &dyn tddy_fs::Fs,
    tokens: &SessionTokens,
    session_id: &str,
    token_file: &Path,
    current_token: &str,
    now_unix: u64,
    margin: Duration,
) -> Result<TokenRenewalStepOutcome, Status> {
    let Some(expiry) = SessionTokenVerifier::unverified_expiry(current_token) else {
        return Ok(TokenRenewalStepOutcome::Refused(
            "the session token is not a readable token".to_string(),
        ));
    };
    if expiry <= now_unix {
        return Ok(TokenRenewalStepOutcome::Refused(
            "the session token has already expired and is never revived".to_string(),
        ));
    }
    if expiry > now_unix.saturating_add(margin.as_secs()) {
        return Ok(TokenRenewalStepOutcome::NotDue);
    }
    let renewed = match tokens.renew_agent(current_token, session_id) {
        Ok(renewed) => renewed,
        Err(refusal) => return Ok(TokenRenewalStepOutcome::Refused(refusal.to_string())),
    };
    fs.write_atomic(
        token_file,
        renewed.session_token.as_bytes(),
        Some(SESSION_TOKEN_FILE_MODE),
    )
    .map_err(|e| {
        Status::internal(format!(
            "rewrite session token file {}: {e}",
            token_file.display()
        ))
    })?;
    Ok(TokenRenewalStepOutcome::Renewed {
        token: renewed.session_token,
        expires_at_unix: renewed.expires_at_unix,
    })
}

/// Spawn a background renewal loop for one active local session that runs
/// [`run_agent_token_renewal_step`] every `check_interval` until `cancel` is triggered or renewal
/// is refused.
#[allow(clippy::too_many_arguments)]
pub fn spawn_session_token_file_renewal(
    fs: Arc<dyn tddy_fs::Fs>,
    tokens: SessionTokens,
    session_id: String,
    token_file: PathBuf,
    initial_token: String,
    check_interval: Duration,
    margin: Duration,
    cancel: CancellationToken,
) -> tokio::task::JoinHandle<()> {
    tokio::spawn(async move {
        let mut current_token = initial_token;
        let mut checks = tokio::time::interval(check_interval);
        loop {
            tokio::select! {
                () = cancel.cancelled() => return,
                _ = checks.tick() => {}
            }
            // The file is what is renewed: a deleted session takes its directory with it.
            if !fs.exists(&token_file) {
                log::info!(
                    "session {session_id}: token file {} is gone; ending its renewal",
                    token_file.display()
                );
                return;
            }
            let now_unix = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or_default();
            match run_agent_token_renewal_step(
                fs.as_ref(),
                &tokens,
                &session_id,
                &token_file,
                &current_token,
                now_unix,
                margin,
            ) {
                Ok(TokenRenewalStepOutcome::NotDue) => {}
                Ok(TokenRenewalStepOutcome::Renewed {
                    token,
                    expires_at_unix,
                }) => {
                    log::info!(
                        "session {session_id}: agent token renewed on disk; expires at unix {expires_at_unix}"
                    );
                    current_token = token;
                }
                Ok(TokenRenewalStepOutcome::Refused(reason)) => {
                    log::warn!(
                        "session {session_id}: agent token renewal refused, stopping: {reason}"
                    );
                    return;
                }
                Err(status) => {
                    log::warn!(
                        "session {session_id}: agent token file rewrite failed, retrying next check: {}",
                        status.message
                    );
                }
            }
        }
    })
}

/// The environment variable a session's agent finds its token file by. Must match
/// `tddy_session_tool_client::session_token::SESSION_TOKEN_FILE_ENV`, which reads it.
pub const SESSION_TOKEN_FILE_ENV: &str = "TDDY_REMOTE_SESSION_TOKEN_FILE";

/// The registry kind of a session's token-file renewal task.
pub const RENEWAL_TASK_KIND: &str = "agent-token-renewal";

/// Renew once less than this much life is left: a quarter of the 24 h agent token TTL. Must match
/// `tddy_session_tool_client::session_token::RENEWAL_MARGIN`.
pub const RENEWAL_MARGIN: Duration = Duration::from_secs(6 * 3600);

/// How often a session's token file is checked.
const RENEWAL_CHECK_INTERVAL: Duration = Duration::from_secs(15 * 60);

/// Persist the agent token a session exports as `TDDY_REMOTE_SESSION_TOKEN` and name the file in
/// the environment pair that goes beside it. For the one-line call of a session's start and resume
/// wiring.
pub fn session_token_file_env(
    fs: &dyn tddy_fs::Fs,
    session_dir: &Path,
    token: &str,
) -> Result<(String, String), Status> {
    let path = write_session_token_file(fs, session_dir, token)?;
    Ok((
        SESSION_TOKEN_FILE_ENV.to_string(),
        path.to_string_lossy().into_owned(),
    ))
}

/// The renewal loop of one session, run as a task of the daemon's registry so a daemon shutdown
/// cancels it with every other task.
struct RenewalTask {
    fs: Arc<dyn tddy_fs::Fs>,
    tokens: SessionTokens,
    session_id: String,
    token_file: PathBuf,
    token: String,
}

#[async_trait]
impl TaskBody for RenewalTask {
    async fn run(self: Box<Self>, ctx: TaskContext) -> TaskStatus {
        let Self {
            fs,
            tokens,
            session_id,
            token_file,
            token,
        } = *self;
        let cancel = ctx.cancel_token();
        let renewal = spawn_session_token_file_renewal(
            fs,
            tokens,
            session_id,
            token_file,
            token,
            RENEWAL_CHECK_INTERVAL,
            RENEWAL_MARGIN,
            cancel.clone(),
        );
        if let Err(e) = renewal.await {
            return TaskStatus::Failed {
                message: format!("token renewal task ended abnormally: {e}"),
            };
        }
        if cancel.is_cancelled() {
            TaskStatus::Cancelled
        } else {
            TaskStatus::Completed { exit_code: None }
        }
    }
}

/// A session's running token-file renewal until its agent has launched: dropping it (a start or
/// resume that failed) cancels the task, and [`SessionTokenRenewal::keep_running`] hands the task
/// over to the agent's exit hook and the session's stop.
pub(crate) struct SessionTokenRenewal {
    cancel: CancellationToken,
    armed: bool,
}

impl SessionTokenRenewal {
    /// The token that ends the renewal; the agent's exit hook cancels it.
    fn exit_token(&self) -> CancellationToken {
        self.cancel.clone()
    }

    /// The agent launched: the renewal outlives this value.
    pub(crate) fn keep_running(mut self) {
        self.armed = false;
    }
}

impl Drop for SessionTokenRenewal {
    fn drop(&mut self) {
        if self.armed {
            self.cancel.cancel();
        }
    }
}

/// Cancel every running token-file renewal of `session_id`.
pub async fn cancel_session_token_file_renewal(registry: &TaskRegistry, session_id: &str) {
    let running = registry
        .list_matching(&TaskFilter {
            kind_prefix: Some(RENEWAL_TASK_KIND.to_string()),
            session_id: Some(session_id.to_string()),
            states: vec![TaskState::Pending, TaskState::Running],
            ..TaskFilter::default()
        })
        .await;
    for task in running {
        registry.cancel_task(&task.id).await;
    }
}

/// Arm `session_id`'s token-file renewal for `token`, the agent token its launch exports and
/// [`session_token_file_env`] wrote to `session_dir`'s token file: nothing without a token (its
/// agent is exported none) or when this daemon signs no tokens. Callers end the session's earlier
/// renewal ([`cancel_session_token_file_renewal`]) before writing the file. The returned guard
/// cancels the new task unless the launch succeeds ([`SessionTokenRenewal::keep_running`]).
pub(crate) async fn arm_session_token_file_renewal(
    registry: &TaskRegistry,
    fs: Arc<dyn tddy_fs::Fs>,
    tokens: Option<SessionTokens>,
    session_id: &str,
    session_dir: &Path,
    token: Option<String>,
) -> Option<SessionTokenRenewal> {
    let token = token?;
    let token_file = session_token_file_path(session_dir);
    let Some(tokens) = tokens else {
        log::warn!(
            "session {session_id}: this daemon signs no tokens; its token file is not renewed"
        );
        return None;
    };
    let handle = registry
        .spawn_with(
            RenewalTask {
                fs,
                tokens,
                session_id: session_id.to_string(),
                token_file,
                token,
            },
            TaskSpec {
                kind: RENEWAL_TASK_KIND.to_string(),
                session_id: session_id.to_string(),
                ..TaskSpec::default()
            },
        )
        .await;
    Some(SessionTokenRenewal {
        cancel: handle.cancel.clone(),
        armed: true,
    })
}

impl crate::launch_ports::LaunchSessions {
    /// Resume renewing the token file of `session_id`'s agent that outlived a daemon restart (a
    /// tmux agent re-attached at startup): the file holds the latest token the previous daemon
    /// renewed, and renewal carries on from it. Nothing is written, and nothing runs when the file
    /// is missing or blank or this daemon signs no tokens.
    pub async fn resume_session_token_file_renewal(&self, session_id: &str, session_dir: &Path) {
        cancel_session_token_file_renewal(&self.task_registry, session_id).await;
        let token_file = session_token_file_path(session_dir);
        let token = match self.fs.read_to_string(&token_file) {
            Ok(contents) => contents.trim().to_string(),
            Err(e) => {
                log::info!(
                    "session {session_id}: no token file to keep renewing ({}): {e}",
                    token_file.display()
                );
                return;
            }
        };
        if token.is_empty() {
            return;
        }
        arm_session_token_file_renewal(
            &self.task_registry,
            Arc::clone(&self.fs),
            self.split_sessions.session_tokens_cloned(),
            session_id,
            session_dir,
            Some(token),
        )
        .await
        .into_iter()
        .for_each(SessionTokenRenewal::keep_running);
    }
}

/// `on_exit`, preceded by cancelling the session's token-file renewal once its agent has exited.
/// With no renewal `on_exit` is returned unchanged; and so it is for an agent run `in_tmux`
/// without an exit hook of its own, since a tmux pane is kept after its agent exits only for a
/// hook that reads it.
pub(crate) fn cancelling_renewal_on_exit(
    on_exit: Option<ExitHook>,
    renewal: Option<&SessionTokenRenewal>,
    in_tmux: bool,
) -> Option<ExitHook> {
    let Some(renewal) = renewal.map(SessionTokenRenewal::exit_token) else {
        return on_exit;
    };
    if in_tmux && on_exit.is_none() {
        return None;
    }
    Some(Box::new(move |capture| {
        Box::pin(async move {
            renewal.cancel();
            if let Some(on_exit) = on_exit {
                on_exit(capture).await;
            }
        })
    }))
}
