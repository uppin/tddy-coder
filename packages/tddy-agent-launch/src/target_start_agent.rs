//! The agent of a session started or resumed on a **target** (`#tab-hardening` 4/4): the target's
//! own, never this host's. Its spec is read from the installed coding agents with its **bare
//! command** as its binary — what the target's login `PATH` resolves — and nothing of the agent is
//! resolved on this host, so a daemon host with no copy of it starts a session on a target that has
//! one. Before anything of the start exists, the target is asked for that command (the probe of
//! `#tab-hardening` 1/4), so a target without the agent fails the start naming it, with no worktree
//! cut and no session recorded. The tools the daemon runs itself — the `tddy-tools` closure its
//! hooks and relays name — stay resolved on this host.
//!
//! A target agent tab already works this way (`opencode_cli_spawn::restore_tabs::new_target_tab`,
//! `#session-liveness` 8/8); this is the session's own start and resume.
//!
//! PRD: docs/ft/daemon/1-WIP/PRD-2026-11-21-target-start-agent.md

use std::path::Path;
use std::sync::Arc;

use tddy_host_service_api::api::agent_sockets::AgentSocketResolver;
use tddy_remote_shell::{ExecRequest, RemoteShell};
use tddy_rpc::Status;
use tddy_service_interface::proto::session::StartSessionRequest;
use tddy_session_split::service_util::InstalledAgentSockets;
use tddy_ssh_key_api::api::{
    KeyLoading, KeyOperation, KeyPrompting, KeyRefusal, KeySettler, OperatorPassphrase,
    PromptContext, PromptWait, SshDestination,
};

use crate::harness_from_spec::{resolve_session_agent_for_user, CliSessionAgent, CliSessionType};
use crate::launch_ports::LaunchSessions;
use crate::remote_agent_launch::{probe_agent_on_target, tab_launch_status};
use crate::spec_launch::HostCodingAgents;

/// The coding agent a CLI session of `kind` runs on a target, read from `agents` without resolving
/// it on this host: its spec, and a tool whose `command` **and** `binary` are the spec's bare
/// command (`claude`, `agent`) — what the target's login `PATH` resolves and the launch on the
/// target runs — never a path of this host, even when this host has the agent installed. The
/// agent's deps (`tddy-tools`) are resolved on this host as
/// [`crate::harness_from_spec::resolve_session_agent`] resolves them: the daemon runs them itself.
///
/// `FAILED_PRECONDITION` for an agent the installed coding agents do not register, and for a dep
/// this host does not hold, naming it.
pub(crate) fn resolve_session_agent_for_target(
    agents: &Arc<HostCodingAgents>,
    kind: CliSessionType,
) -> Result<CliSessionAgent, Status> {
    let agents = Arc::clone(agents);
    let agent = agents
        .resolve_for_target(kind.spec_id)
        .map_err(|e| Status::failed_precondition(e.to_string()))?;
    Ok(CliSessionAgent {
        kind,
        agent,
        agents,
    })
}

/// Ask the target `shell` reaches whether its login shell finds `session_agent`'s bare command —
/// `probe_agent_on_target` (`#tab-hardening` 1/4), one call through the port, run from the login's
/// own directory (`.`): a start has no worktree on the target yet, and a resume whose worktree is
/// gone there must be told so by its launch, not as a missing agent.
///
/// Its refusal says what a target tab's says (`tab_launch_status`): `FAILED_PRECONDITION` naming
/// the command for an agent the target does not have, `UNAVAILABLE` with the transport's own reason
/// for a target that cannot be reached.
pub(crate) async fn require_the_agent_on_the_target(
    shell: &dyn RemoteShell,
    session_agent: &CliSessionAgent,
) -> Result<(), Status> {
    probe_agent_on_target(
        shell,
        Path::new("."),
        &session_agent.agent.tool.binary.to_string_lossy(),
    )
    .await
    .map_err(|e| tab_launch_status(&e))
}

/// Ask the target `shell` reaches whether its login shell finds `tmux`, for a start or resume that
/// asks for a tmux run there ([`crate::remote_agent_launch::probe_tmux_on_target`], from the
/// login's own directory). A target without tmux is refused `FAILED_PRECONDITION` naming tmux —
/// never run without it — and an unreachable one `UNAVAILABLE`.
pub(crate) async fn require_tmux_on_the_target(shell: &dyn RemoteShell) -> Result<(), Status> {
    crate::remote_agent_launch::probe_tmux_on_target(shell, Path::new("."))
        .await
        .map_err(|e| tab_launch_status(&e))
}

/// The git URL a target start's git reaches: the registered project's `git_url`, or for a start on
/// a `repo_path`, that repo's `origin` read on the target. `None` — nothing for git over SSH to
/// reach, so no key is asked about — when the start names neither a registered project nor a repo
/// with an `origin`: a project that is not registered refuses the start at its worktree step, and
/// a repo without an `origin` has no remote for git to reach.
pub(crate) async fn the_git_url_of_a_target_start(
    projects: &dyn tddy_projects::project_storage::ProjectStore,
    tddy_data_dir: &Path,
    req: &StartSessionRequest,
    os_user: &str,
    shell: &dyn RemoteShell,
) -> Option<String> {
    let repo_path = req.repo_path.trim();
    if !repo_path.is_empty() {
        return the_origin_of_the_repo_on_the_target(shell, repo_path).await;
    }
    let project_id = req.project_id.trim();
    if project_id.is_empty() {
        return None;
    }
    tddy_session_split::service_util::find_registered_project(
        projects,
        &tddy_daemon_kernel::user_paths::OsUserDirs,
        tddy_data_dir,
        os_user,
        project_id,
    )
    .ok()
    .map(|(_, project)| project.git_url)
}

/// The `origin` of the repo at `repo_path` on the target `shell` reaches: `None` when it names
/// none — a repo with no `origin` has no remote for git over SSH to reach there.
///
/// `git remote get-url` applies `url.<base>.insteadOf` rewriting, so a checkout whose fetch is
/// kept local that way (an `insteadOf` of its ssh URL to the clone itself, as the stand-in
/// targets of `target_git_key_session_acceptance` do) reads back as a local path — and the
/// resumed key check would conclude nothing over SSH is reached and ask nothing, while the
/// configured origin still names the ssh key git needs. When the effective URL is a local path
/// but the configured `remote.origin.url` is ssh, the configured URL is the one that names the
/// key. A deliberate redirect to another scheme is trusted: nothing over SSH is reached there.
pub(crate) async fn the_origin_of_the_repo_on_the_target(
    shell: &dyn RemoteShell,
    repo_path: &str,
) -> Option<String> {
    let quoted = tddy_core::ssh_exec::shell_single_quote(repo_path);
    let effective = read_git_output(shell, &quoted, "remote get-url origin").await?;
    if SshDestination::of_git_url(&effective).is_some() {
        return Some(effective);
    }
    // Not ssh as git reads it — but an `insteadOf` to a local path must not blind the key
    // check to the ssh origin it rewrites. A redirect to another scheme (https) is the
    // operator's own routing: nothing over SSH is reached.
    if effective.contains("://") {
        return None;
    }
    let configured = read_git_output(shell, &quoted, "config --get remote.origin.url").await?;
    SshDestination::of_git_url(&configured)
        .is_some()
        .then_some(configured)
}

/// One `git -C <quoted> <args>` on the target, trimmed: `None` when it fails or answers blank.
async fn read_git_output(shell: &dyn RemoteShell, quoted: &str, args: &str) -> Option<String> {
    let output = shell
        .exec(ExecRequest::new(
            crate::remote_agent_launch::target_login_run(&format!("git -C {quoted} {args}")),
        ))
        .await
        .ok()?;
    (output.status == 0)
        .then(|| String::from_utf8_lossy(&output.stdout).trim().to_string())
        .filter(|url| !url.is_empty())
}

/// Settle the key of the host `git_url` reaches over SSH, with no ssh options, on the machine
/// `shell` reaches. `Ok` at once for a remote that is not reached over SSH.
async fn settle_git_key(
    settler: &dyn KeySettler,
    shell: &dyn RemoteShell,
    git_url: &str,
    prompting: KeyPrompting<'_>,
    loading: &KeyLoading,
) -> Result<(), KeyRefusal> {
    match SshDestination::of_git_url(git_url) {
        Some(destination) => settler
            .settle_key(shell, &destination, prompting, loading)
            .await
            .map(|_| ()),
        None => Ok(()),
    }
}

/// The resumed target session's git key, asked before anything is re-wired (`#target-key` 1/3):
/// the worktree's `origin`, read on the target, and the key settled there with `settler`,
/// `prompting` and `loading`. A session that forwards the operator's agent
/// is not asked; a session with no target, a worktree that names no `origin`, and a worktree that
/// is gone — the origin read fails — have nothing for git over SSH to reach.
pub(crate) async fn settle_the_resumed_git_key_on_the_target(
    settler: &dyn KeySettler,
    target_shell: Option<&dyn RemoteShell>,
    repo_path: Option<&str>,
    prompting: KeyPrompting<'_>,
    loading: &KeyLoading,
) -> Result<(), Status> {
    let Some(shell) = target_shell else {
        return Ok(());
    };
    let Some(repo_path) = repo_path.map(str::trim).filter(|path| !path.is_empty()) else {
        return Ok(());
    };
    let Some(git_url) = the_origin_of_the_repo_on_the_target(shell, repo_path).await else {
        return Ok(());
    };
    settle_git_key(settler, shell, &git_url, prompting, loading)
        .await
        .map_err(|refusal| refusal.status())
}

/// Whether a start may ask for a key's passphrase: a daemon with no askpass endpoint or a caller
/// with no GitHub user cannot. [`KeyPrompting::FailFast`] otherwise, waiting `wait`
/// about `operation` — except that a start an agent tool made — the `StartSession` exec tool and
/// `spawn_conversation` always name the session they act for in `orchestrator_session_id`, the
/// New-session form never does — waits [`PromptWait::MidSession`] instead: nobody is
/// at a form to answer, so the owner of the orchestrating session is asked through the inbox,
/// where the prompt can outlive the start.
fn start_prompting<'a>(
    req: &StartSessionRequest,
    operator: Option<&'a str>,
    asker: Option<&'a dyn OperatorPassphrase>,
    wait: PromptWait,
    operation: KeyOperation,
) -> KeyPrompting<'a> {
    let wait = if !req.orchestrator_session_id.trim().is_empty() {
        PromptWait::MidSession
    } else {
        wait
    };
    match (operator, asker) {
        (Some(operator), Some(asker)) => KeyPrompting::AskOperator {
            operator,
            asker,
            wait,
            context: PromptContext {
                // The start's own session does not exist yet: the prompt belongs to the session
                // that is orchestrating it, when an agent tool made the start.
                session_id: Some(req.orchestrator_session_id.trim())
                    .filter(|session_id| !session_id.is_empty())
                    .map(str::to_string),
                operation,
            },
        },
        _ => KeyPrompting::FailFast,
    }
}

/// The prompting a start `req` may do ([`KeyPrompting`]):
/// [`KeyPrompting::FailFast`] for a daemon with no askpass endpoint or a caller with
/// no GitHub user; [`KeyPrompting::AskOperator`] otherwise, waiting
/// [`PromptWait::AtStart`] about the start's clone — except that a start an agent
/// tool made waits [`PromptWait::MidSession`] instead: its owner is asked through
/// the inbox of the orchestrating session the tool named, where the prompt can outlive the start.
pub(crate) fn start_key_prompting<'a>(
    req: &StartSessionRequest,
    operator: Option<&'a str>,
    asker: Option<&'a dyn OperatorPassphrase>,
) -> KeyPrompting<'a> {
    start_prompting(
        req,
        operator,
        asker,
        PromptWait::AtStart,
        KeyOperation::Clone,
    )
}

/// The prompting a start's connection key is settled with, the same rule
/// [`start_key_prompting`] applies — a daemon with no askpass endpoint and a caller with no GitHub
/// user fail fast, and an agent tool's start asks its owner with the mid-session wait — but about
/// the daemon host's own ssh to the target
/// ([`KeyOperation::TargetConnection`]), not the start's clone.
pub(crate) fn start_connection_key_prompting<'a>(
    req: &StartSessionRequest,
    operator: Option<&'a str>,
    asker: Option<&'a dyn OperatorPassphrase>,
) -> KeyPrompting<'a> {
    start_prompting(
        req,
        operator,
        asker,
        PromptWait::AtStart,
        KeyOperation::TargetConnection,
    )
}

impl LaunchSessions {
    /// The key the daemon host dials the target of `req` with, settled for a start
    /// ([`Self::settle_the_target_connection_key`]) — asked for through the start's own asker, so
    /// the wait is a step of the start that ends when the start is cancelled or runs out of time.
    pub(crate) async fn settle_the_start_connection_key(
        &self,
        req: &StartSessionRequest,
        os_user: &str,
        progress: &tddy_session_files_api::api::attachment_progress::AttachmentProgressSink,
        bounds: crate::start_key_unlock::StartBounds<'_>,
    ) -> Result<(), Status> {
        let target = crate::remote_agent_launch::session_target_of_proto(req.target.as_ref())
            .map_err(|e| Status::invalid_argument(e.to_string()))?;
        let Some(target) = target else {
            return Ok(());
        };
        let operator = self.operator_of(req);
        let operator = operator.as_deref();
        let asker = self.start_key_asker(progress, bounds);
        let asker = asker.as_ref().map(|asker| asker as &dyn OperatorPassphrase);
        let prompting = start_connection_key_prompting(req, operator, asker);
        self.settle_the_target_connection_key(
            Some(&target),
            os_user,
            prompting,
            &self.the_daemon_host_key_loading(),
        )
        .await
    }

    /// The key git uses on the target `shell` reaches, settled for a start (`#target-key` 1/3):
    /// asked for through the start's own asker, as for [`Self::settle_the_start_connection_key`].
    /// Nothing to settle for a start with no target, or whose project is not reached over SSH.
    pub(crate) async fn settle_the_start_git_key(
        &self,
        req: &StartSessionRequest,
        os_user: &str,
        shell: &Option<Arc<dyn RemoteShell>>,
        progress: &tddy_session_files_api::api::attachment_progress::AttachmentProgressSink,
        bounds: crate::start_key_unlock::StartBounds<'_>,
    ) -> Result<(), Status> {
        let Some(shell) = shell else {
            return Ok(());
        };
        let Some(git_url) = the_git_url_of_a_target_start(
            &tddy_projects::project_storage::FileProjectStore::new(self.fs.clone()),
            &self.tddy_data_dir,
            req,
            os_user,
            shell.as_ref(),
        )
        .await
        else {
            return Ok(());
        };
        let operator = self.operator_of(req);
        let operator = operator.as_deref();
        let asker = self.start_key_asker(progress, bounds);
        let asker = asker.as_ref().map(|asker| asker as &dyn OperatorPassphrase);
        let prompting = start_key_prompting(req, operator, asker);
        settle_git_key(
            &*self.key_settler,
            shell.as_ref(),
            &git_url,
            prompting,
            &self.the_target_key_loading(),
        )
        .await
        .map_err(|refusal| refusal.status())
    }

    /// The GitHub user whose session token `req` carries, if the token resolves to one.
    pub(crate) fn operator_of(&self, req: &StartSessionRequest) -> Option<String> {
        Some((self.user_resolver)(&req.session_token).unwrap_or_default())
            .filter(|operator| !operator.is_empty())
    }

    /// The daemon's askpass endpoint as the asker of a running start; `None` for a daemon with
    /// none, where a locked key fails fast.
    fn start_key_asker<'a>(
        &'a self,
        progress: &'a tddy_session_files_api::api::attachment_progress::AttachmentProgressSink,
        bounds: crate::start_key_unlock::StartBounds<'a>,
    ) -> Option<crate::start_key_unlock::StartKeyAsker<'a>> {
        self.askpass.as_ref().map(|askers| {
            crate::start_key_unlock::StartKeyAsker::new(
                askers.key.as_ref(),
                progress,
                bounds.cancel,
                bounds.expires_at,
            )
        })
    }

    /// The key the daemon host dials the plain-ssh `target` with, settled as the session's OS user
    /// before the first dial ([`crate::target_connection_key`], `#key-unlock` 6/7): checked with
    /// `ssh -G <alias>` on this host, asked for when it is locked and `prompting` allows it, and
    /// loaded into the OS user's agent with `loading`. A session that forwards its agent is settled
    /// too — forwarding moves keys into the target, and this host still needs the connection key to
    /// dial out. `Ok` at once for no target — the session runs here — and for a Coder target, whose
    /// workspace authenticates through `coder`: no ssh of this host dials it, which
    /// [`crate::target_connection_key::settle_the_connection_key`]'s `SshShell` parameter states as
    /// a type.
    pub(crate) async fn settle_the_target_connection_key(
        &self,
        target: Option<&tddy_core::SessionTarget>,
        os_user: &str,
        prompting: KeyPrompting<'_>,
        loading: &KeyLoading,
    ) -> Result<(), Status> {
        let Some(target) = target else {
            return Ok(());
        };
        let tddy_core::SessionTarget::Ssh { config_host, .. } = target else {
            return Ok(());
        };
        // Where the OS user's agent is. "Looked, found none" is not a refusal here: a key without
        // a passphrase needs no agent, and a locked one is refused by the settle, naming the
        // missing agent. A lookup that could not be made is the daemon's own fault, and is.
        let agent_socket = match InstalledAgentSockets.socket_for(os_user) {
            Ok(socket) => socket,
            Err(reason) => {
                return Err(Status::unavailable(format!(
                    "the daemon could not look for {os_user}'s ssh-agent: {reason}"
                )));
            }
        };
        let mut shell = tddy_spawn::os_user_shell::OsUserShell::new(
            os_user.to_string(),
            self.spawn_backend.clone(),
            self.fs.clone(),
        );
        if let Some(socket) = agent_socket {
            shell = shell.with_agent_socket(socket);
        }
        crate::target_connection_key::settle_the_connection_key(
            &*self.key_settler,
            &shell,
            &tddy_remote_shell::SshShell::new(config_host.trim()),
            prompting,
            loading,
        )
        .await
    }

    /// The coding agent a CLI session of `kind` runs as `os_user`, settled where it runs: with
    /// no `target`, resolved on this host for that user
    /// ([`crate::harness_from_spec::resolve_session_agent_for_user`]); on the target `target`
    /// reaches, read from its spec without a host binary ([`resolve_session_agent_for_target`])
    /// and then asked of the target ([`require_the_agent_on_the_target`]) — and, for a tmux run
    /// there, tmux too ([`require_tmux_on_the_target`]). A start settles it before its prelude and
    /// its worktree cut, a resume before it re-wires anything.
    pub(crate) async fn agent_to_launch(
        &self,
        kind: CliSessionType,
        target: &Option<Arc<dyn RemoteShell>>,
        in_tmux: bool,
        os_user: &str,
    ) -> Result<CliSessionAgent, Status> {
        let Some(shell) = target else {
            return resolve_session_agent_for_user(&self.fs, &self.coding_agents, kind, os_user)
                .await;
        };
        let session_agent = resolve_session_agent_for_target(&self.coding_agents, kind)?;
        require_the_agent_on_the_target(&**shell, &session_agent).await?;
        if in_tmux {
            require_tmux_on_the_target(&**shell).await?;
        }
        Ok(session_agent)
    }

    /// The shell the target `req` names is reached through, resolved as the caller before anything
    /// of the start exists; `None` for a start on this host. A target that cannot be resolved — a
    /// malformed one, a Coder account whose vault is locked or does not hold it — refuses the start
    /// here.
    pub(crate) fn start_target_shell(
        &self,
        req: &StartSessionRequest,
    ) -> Result<Option<Arc<dyn RemoteShell>>, Status> {
        let target = crate::remote_agent_launch::session_target_of_proto(req.target.as_ref())
            .map_err(|e| Status::invalid_argument(e.to_string()))?;
        let Some(target) = target else {
            return Ok(None);
        };
        crate::opencode_cli_spawn::session_start::shell_for_session_target(
            &target,
            &(self.user_resolver)(&req.session_token).unwrap_or_default(),
            self.coder_credentials.as_ref(),
        )
        .map(Some)
    }
}

#[cfg(test)]
mod tests;
