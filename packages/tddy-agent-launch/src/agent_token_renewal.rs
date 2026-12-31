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
//! [`tddy_daemon_auth_session_tokens::SessionTokens::renew_agent`], and stops cleanly when the session ends or
//! renewal is refused. Expired tokens are never revived, and `hook_token` never mints tokens.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use async_trait::async_trait;
use tddy_cli_sessions::cli_session_manager::ExitHook;

use crate::agent_session_home::AgentSessionHome;
use tddy_daemon_auth_session_tokens::SessionTokens;
use tddy_github_session_token::SessionTokenVerifier;
use tddy_rpc::Status;
use tddy_task_api::api::{
    TaskBody, TaskContext, TaskFilter, TaskSpec, TaskState, TaskStatus, Tasks,
};
use tokio_util::sync::CancellationToken;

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

/// Write `token` to `path` atomically, owner-only.
fn write_token_atomically(
    fs: &dyn tddy_fs_contract::Fs,
    path: &Path,
    token: &str,
) -> Result<(), Status> {
    fs.write_atomic(path, token.as_bytes(), Some(SESSION_TOKEN_FILE_MODE))
        .map_err(|e| Status::internal(format!("write session token file {}: {e}", path.display())))
}

/// Write `token` atomically (`0600`) to `<session_dir>/agent-session-token`, returning the path.
pub fn write_session_token_file(
    fs: &dyn tddy_fs_contract::Fs,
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
    write_token_atomically(fs, &path, token)?;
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
    fs: &dyn tddy_fs_contract::Fs,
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
    write_token_atomically(fs, token_file, &renewed.session_token)?;
    Ok(TokenRenewalStepOutcome::Renewed {
        token: renewed.session_token,
        expires_at_unix: renewed.expires_at_unix,
    })
}

/// [`run_agent_token_renewal_step`] on the token file of `home`, whichever kind it is: the daemon's
/// session directory through `fs`, the user's own session home through that
/// user's shell. What the renewal loop runs on every check.
pub async fn run_agent_token_renewal_step_in(
    fs: &dyn tddy_fs_contract::Fs,
    home: &AgentSessionHome,
    tokens: &SessionTokens,
    session_id: &str,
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
    match home {
        AgentSessionHome::Daemon(dir) => {
            write_token_atomically(fs, &session_token_file_path(dir), &renewed.session_token)?;
        }
        AgentSessionHome::User(user_home) => {
            user_home
                .write_owner_only(SESSION_TOKEN_FILE_NAME, renewed.session_token.as_bytes())
                .await?;
        }
    }
    Ok(TokenRenewalStepOutcome::Renewed {
        token: renewed.session_token,
        expires_at_unix: renewed.expires_at_unix,
    })
}

/// The renewal of one session's token file: what its loop holds between checks.
struct RenewalLoop {
    fs: Arc<dyn tddy_fs_contract::Fs>,
    home: AgentSessionHome,
    tokens: SessionTokens,
    session_id: String,
    token: String,
    margin: Duration,
}

impl RenewalLoop {
    /// Check every `check_interval` until `cancel` fires or a check says to stop.
    async fn run(mut self, check_interval: Duration, cancel: &CancellationToken) {
        let mut checks = tokio::time::interval(check_interval);
        loop {
            tokio::select! {
                () = cancel.cancelled() => return,
                _ = checks.tick() => {}
            }
            if !self.check_once().await {
                return;
            }
        }
    }

    /// One check; `false` when the loop must end.
    async fn check_once(&mut self) -> bool {
        let session_id = &self.session_id;
        // The file is what is renewed: a deleted session takes its directory with it.
        let token_file = session_token_file_path(self.home.dir());
        let file_present = match &self.home {
            AgentSessionHome::Daemon(_) => self.fs.exists(&token_file),
            AgentSessionHome::User(user_home) => {
                match user_home.read(SESSION_TOKEN_FILE_NAME).await {
                    Ok(Some(_)) => true,
                    Ok(None) => false,
                    Err(status) => {
                        log::warn!(
                            "session {session_id}: the token file in the user's session home could not be read, retrying next check: {}",
                            status.message
                        );
                        return true;
                    }
                }
            }
        };
        if !file_present {
            log::info!(
                "session {session_id}: token file {} is gone; ending its renewal",
                token_file.display()
            );
            return false;
        }
        let Some(now_unix) = unix_now() else {
            log::warn!("session {session_id}: the clock is before the unix epoch; check skipped");
            return true;
        };
        let current_token = self.token.clone();
        match run_agent_token_renewal_step_in(
            self.fs.as_ref(),
            &self.home,
            &self.tokens,
            session_id,
            &current_token,
            now_unix,
            self.margin,
        )
        .await
        {
            Ok(TokenRenewalStepOutcome::NotDue) => true,
            Ok(TokenRenewalStepOutcome::Renewed {
                token,
                expires_at_unix,
            }) => {
                log::info!(
                    "session {session_id}: agent token renewed on disk; expires at unix {expires_at_unix}"
                );
                self.token = token;
                true
            }
            Ok(TokenRenewalStepOutcome::Refused(reason)) => {
                log::warn!("session {session_id}: agent token renewal refused, stopping: {reason}");
                false
            }
            Err(status) => {
                log::warn!(
                    "session {session_id}: agent token file rewrite failed, retrying next check: {}",
                    status.message
                );
                true
            }
        }
    }
}

/// Seconds since the unix epoch, `None` for a clock before it.
fn unix_now() -> Option<u64> {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()
        .map(|elapsed| elapsed.as_secs())
}

/// Spawn a background renewal loop for one active local session that runs
/// [`run_agent_token_renewal_step`] every `check_interval` until `cancel` is triggered or renewal
/// is refused.
#[allow(clippy::too_many_arguments)]
pub fn spawn_session_token_file_renewal(
    fs: Arc<dyn tddy_fs_contract::Fs>,
    tokens: SessionTokens,
    session_id: String,
    token_file: PathBuf,
    initial_token: String,
    check_interval: Duration,
    margin: Duration,
    cancel: CancellationToken,
) -> tokio::task::JoinHandle<()> {
    let session_dir = token_file
        .parent()
        .map_or_else(|| PathBuf::from("."), Path::to_path_buf);
    let renewal = RenewalLoop {
        fs,
        home: AgentSessionHome::Daemon(session_dir),
        tokens,
        session_id,
        token: initial_token,
        margin,
    };
    tokio::spawn(async move { renewal.run(check_interval, &cancel).await })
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

/// The environment pair that names `session_dir`'s token file to an agent and its tools.
pub(crate) fn session_token_file_env_pair(session_dir: &Path) -> (String, String) {
    (
        SESSION_TOKEN_FILE_ENV.to_string(),
        session_token_file_path(session_dir)
            .to_string_lossy()
            .into_owned(),
    )
}

/// The renewal loop of one session, run as a task of the daemon's registry so a daemon shutdown
/// cancels it with every other task.
struct RenewalTask(RenewalLoop);

#[async_trait]
impl TaskBody for RenewalTask {
    async fn run(self: Box<Self>, ctx: TaskContext) -> TaskStatus {
        let cancel = ctx.cancel_token();
        self.0.run(RENEWAL_CHECK_INTERVAL, &cancel).await;
        if cancel.is_cancelled() {
            TaskStatus::Cancelled
        } else {
            TaskStatus::Completed { exit_code: None }
        }
    }
}

/// A session's token file as its agent's launch exports it, and its renewal until the agent has
/// launched: dropping it (a start or resume that failed) cancels the renewal task, and
/// [`SessionTokenRenewal::keep_running`] hands the task over to the agent's exit hook and the
/// session's stop.
pub(crate) struct SessionTokenRenewal {
    /// The renewal task's cancellation; `None` when this daemon signs no tokens to renew with.
    cancel: Option<CancellationToken>,
    armed: bool,
    env_pair: (String, String),
}

impl SessionTokenRenewal {
    /// Add the environment pair naming the token file to `env`, when the agent exports one.
    pub(crate) fn export(renewal: &Option<Self>, env: &mut Vec<(String, String)>) {
        env.extend(renewal.as_ref().map(|renewal| renewal.env_pair.clone()));
    }

    /// `on_exit`, preceded by cancelling the session's token-file renewal once its agent has
    /// exited. With no renewal `on_exit` is returned unchanged; and so it is for an agent run
    /// `in_tmux` without an exit hook of its own, since a tmux pane is kept after its agent exits
    /// only for a hook that reads it.
    pub(crate) fn cancelling_on_exit(
        on_exit: Option<ExitHook>,
        renewal: &Option<Self>,
        in_tmux: bool,
    ) -> Option<ExitHook> {
        let Some(cancel) = renewal.as_ref().and_then(|renewal| renewal.cancel.clone()) else {
            return on_exit;
        };
        if in_tmux && on_exit.is_none() {
            return None;
        }
        Some(Box::new(move |capture| {
            Box::pin(async move {
                cancel.cancel();
                if let Some(on_exit) = on_exit {
                    on_exit(capture).await;
                }
            })
        }))
    }

    /// The agent launched: the renewal outlives `renewal`.
    pub(crate) fn keep_running(renewal: Option<Self>) {
        if let Some(mut renewal) = renewal {
            renewal.armed = false;
        }
    }
}

impl Drop for SessionTokenRenewal {
    fn drop(&mut self) {
        if let (true, Some(cancel)) = (self.armed, &self.cancel) {
            cancel.cancel();
        }
    }
}

/// Cancel every running token-file renewal of `session_id` and wait until each has ended, so none
/// can still write the file afterwards.
pub async fn cancel_session_token_file_renewal(registry: &dyn Tasks, session_id: &str) {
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
        let mut status = task.status_watch();
        if status.wait_for(TaskStatus::is_terminal).await.is_err() {
            log::warn!("session {session_id}: a token renewal task vanished before it ended");
        }
    }
}

/// What starts a session's token-file renewal: the daemon's task registry, filesystem and token
/// signer (`None` for a daemon that signs no tokens).
#[derive(Clone)]
pub(crate) struct TokenRenewalSite {
    pub(crate) registry: Arc<dyn Tasks>,
    pub(crate) fs: Arc<dyn tddy_fs_contract::Fs>,
    pub(crate) tokens: Option<SessionTokens>,
}

/// Begin `session_id`'s token file for the agent token its launch exports (`None`: an agent
/// exported none): the session's earlier renewal has ended before the file is written again, the
/// file is written, and renewal starts. The result is dropped (cancelling the renewal) if the
/// launch fails, and [`SessionTokenRenewal::keep_running`] once it succeeds.
///
/// The file is in the session's agent session home: the daemon's session directory when the agent
/// runs as this daemon's user, the user's own `~/.tddy/sessions/<id>` — written, renewed and read
/// as that user — when it runs as another.
pub(crate) async fn begin_session_token_renewal(
    site: &TokenRenewalSite,
    session_id: &str,
    home: &AgentSessionHome,
    token: Option<&str>,
) -> Result<Option<SessionTokenRenewal>, Status> {
    cancel_session_token_file_renewal(&*site.registry, session_id).await;
    let Some(token) = token else {
        return Ok(None);
    };
    let token_file_dir = match home {
        AgentSessionHome::Daemon(dir) => {
            write_session_token_file(site.fs.as_ref(), dir, token)?;
            dir.clone()
        }
        AgentSessionHome::User(user_home) => {
            user_home
                .write_owner_only(SESSION_TOKEN_FILE_NAME, token.as_bytes())
                .await?;
            user_home.dir().to_path_buf()
        }
    };
    let cancel = site.arm(session_id, home.clone(), token.to_string()).await;
    Ok(Some(SessionTokenRenewal {
        cancel,
        armed: true,
        env_pair: session_token_file_env_pair(&token_file_dir),
    }))
}

impl TokenRenewalSite {
    /// Start renewing `home`'s token file from `token`; the task's cancellation, `None`
    /// when this daemon signs no tokens.
    async fn arm(
        &self,
        session_id: &str,
        home: AgentSessionHome,
        token: String,
    ) -> Option<CancellationToken> {
        let Some(tokens) = self.tokens.clone() else {
            log::warn!(
                "session {session_id}: this daemon signs no tokens; its token file is not renewed"
            );
            return None;
        };
        let renewal = RenewalLoop {
            fs: Arc::clone(&self.fs),
            home,
            tokens,
            session_id: session_id.to_string(),
            token,
            margin: RENEWAL_MARGIN,
        };
        let handle = self
            .registry
            .spawn_with(
                Box::new(RenewalTask(renewal)),
                TaskSpec {
                    kind: RENEWAL_TASK_KIND.to_string(),
                    session_id: session_id.to_string(),
                    ..TaskSpec::default()
                },
            )
            .await;
        Some(handle.cancel.clone())
    }

    /// Resume renewing the token file of `session_id`'s agent that outlived a daemon restart: the
    /// file holds the latest token the previous daemon renewed, and renewal carries on from it.
    /// Nothing is written, and nothing runs when the file is missing or blank.
    pub(crate) async fn resume(&self, session_id: &str, home: &AgentSessionHome) {
        cancel_session_token_file_renewal(&*self.registry, session_id).await;
        let token_file = session_token_file_path(home.dir());
        let token = match home {
            AgentSessionHome::Daemon(_) => match self.fs.read_to_string(&token_file) {
                Ok(contents) => contents.trim().to_string(),
                Err(e) => {
                    log::info!(
                        "session {session_id}: no token file to keep renewing ({}): {e}",
                        token_file.display()
                    );
                    return;
                }
            },
            AgentSessionHome::User(user_home) => {
                match user_home.read(SESSION_TOKEN_FILE_NAME).await {
                    Ok(Some(bytes)) => String::from_utf8_lossy(&bytes).trim().to_string(),
                    Ok(None) => {
                        log::info!(
                            "session {session_id}: no token file to keep renewing ({})",
                            token_file.display()
                        );
                        return;
                    }
                    Err(status) => {
                        log::warn!(
                            "session {session_id}: the token file {} in the user's session home could not be read: {}",
                            token_file.display(),
                            status.message
                        );
                        return;
                    }
                }
            }
        };
        if !token.is_empty() {
            self.arm(session_id, home.clone(), token).await;
        }
    }
}

impl crate::launch_ports::LaunchSessions {
    /// What starts a session's token-file renewal on this daemon.
    pub(crate) fn token_renewal_site(&self) -> TokenRenewalSite {
        TokenRenewalSite {
            registry: Arc::clone(&self.task_registry),
            fs: Arc::clone(&self.fs),
            tokens: self.split_sessions.session_tokens_cloned(),
        }
    }

    /// Resume renewing the token file of `session_id`'s agent that outlived a daemon restart (a
    /// tmux agent re-attached at startup); see [`TokenRenewalSite::resume`]. The file is in the
    /// agent session home of the session's OS user (`os_user`): the user's own home on a
    /// supervised host, the daemon's session directory otherwise. A home that cannot be resolved
    /// resumes nothing — the files are never read from the daemon's directory instead.
    pub async fn resume_session_token_file_renewal(
        &self,
        session_id: &str,
        os_user: &str,
        session_dir: &Path,
    ) {
        let home = match crate::agent_session_home::agent_session_home_for(
            &self.fs,
            os_user,
            session_id,
            session_dir,
        ) {
            Ok(home) => home,
            Err(status) => {
                log::warn!(
                    "session {session_id}: its agent session home could not be resolved, so its token file is not renewed: {}",
                    status.message
                );
                return;
            }
        };
        self.token_renewal_site().resume(session_id, &home).await;
    }
}

#[cfg(test)]
mod agent_token_renewal_tests;
