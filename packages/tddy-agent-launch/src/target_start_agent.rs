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

use tddy_remote_shell::{ExecRequest, RemoteShell};
use tddy_rpc::Status;
use tddy_service::proto::session::StartSessionRequest;

use crate::harness_from_spec::{resolve_session_agent, CliSessionAgent, CliSessionType};
use crate::launch_ports::LaunchSessions;
use crate::remote_agent_launch::{probe_agent_on_target, tab_launch_status};
use crate::spec_launch::HostCodingAgents;
pub(crate) use crate::target_key_passphrase::KeyPrompting;

/// The coding agent a CLI session of `kind` runs on a target, read from `agents` without resolving
/// it on this host: its spec, and a tool whose `command` **and** `binary` are the spec's bare
/// command (`claude`, `agent`) — what the target's login `PATH` resolves and the launch on the
/// target runs — never a path of this host, even when this host has the agent installed. The
/// agent's deps (`tddy-tools`) are resolved on this host as [`resolve_session_agent`] resolves
/// them: the daemon runs them itself.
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

/// Ask the target `shell` reaches whether its git can reach `git_url` without the operator's
/// machine ([`crate::target_git_key::check_git_key_on_the_target`]), for a start or resume that
/// does not forward the operator's agent (`#target-key` 1/3). A session whose shell forwards the
/// agent chose to depend on this machine: it is not asked, and nothing runs on the target.
///
/// `FAILED_PRECONDITION` naming the target, the key and the fix for a key that would need the
/// operator's machine; `UNAVAILABLE` for a target that cannot be reached.
pub(crate) async fn require_the_git_key_on_the_target(
    shell: &dyn RemoteShell,
    git_url: &str,
) -> Result<(), Status> {
    if shell.agent_forwarding() == tddy_remote_shell::AgentForwarding::On {
        // The session chose to depend on the machine it starts from: nothing runs on the target.
        return Ok(());
    }
    crate::target_git_key::check_git_key_on_the_target(shell, git_url)
        .await
        .map(|_key| ())
        .map_err(|failure| failure.status())
}

/// The git URL a target start's git reaches: the registered project's `git_url`, or for a start on
/// a `repo_path`, that repo's `origin` read on the target. `None` — nothing for git over SSH to
/// reach, so no key is asked about — when the start names neither a registered project nor a repo
/// with an `origin`: a project that is not registered refuses the start at its worktree step, and
/// a repo without an `origin` has no remote for git to reach.
pub(crate) async fn the_git_url_of_a_target_start(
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
    tddy_session_split::service_util::find_registered_project(tddy_data_dir, os_user, project_id)
        .ok()
        .map(|(_, project)| project.git_url)
}

/// The `origin` of the repo at `repo_path` on the target `shell` reaches: `None` when it names
/// none — a repo with no `origin` has no remote for git over SSH to reach there.
pub(crate) async fn the_origin_of_the_repo_on_the_target(
    shell: &dyn RemoteShell,
    repo_path: &str,
) -> Option<String> {
    let output = shell
        .exec(ExecRequest::new(
            crate::remote_agent_launch::target_login_run(&format!(
                "git -C {} remote get-url origin",
                tddy_core::ssh_exec::shell_single_quote(repo_path)
            )),
        ))
        .await
        .ok()?;
    if output.status != 0 {
        return None;
    }
    let url = String::from_utf8_lossy(&output.stdout).trim().to_string();
    (!url.is_empty()).then_some(url)
}

/// The resumed target session's git key, asked before anything is re-wired (`#target-key` 1/3):
/// the worktree's `origin`, read on the target, and the key checked there. A session that forwards
/// the operator's agent is not asked; a session with no target, a worktree that names no `origin`,
/// and a worktree that is gone — the origin read fails — have nothing for git over SSH to reach.
pub(crate) async fn require_the_resumed_git_key_on_the_target(
    target_shell: Option<&dyn RemoteShell>,
    repo_path: Option<&str>,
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
    require_the_git_key_on_the_target(shell, &git_url).await
}

/// The prompting a start `req` may do ([`KeyPrompting`]): [`KeyPrompting::FailFast`] for a start an agent tool made —
/// the `StartSession` exec tool and `spawn_conversation` always name the session they act for in
/// `orchestrator_session_id`, the New-session form never does — and for a daemon with no askpass
/// endpoint or a caller with no GitHub user; [`KeyPrompting::AskOperator`] otherwise.
// FIXME(#target-key 3/3): called from `start_cli_harness` once green wires it.
#[allow(dead_code)]
pub(crate) fn start_key_prompting<'a>(
    req: &StartSessionRequest,
    operator: Option<&'a str>,
    asker: Option<&'a dyn crate::target_key_passphrase::OperatorPassphrase>,
) -> KeyPrompting<'a> {
    let _ = (req, operator, asker);
    todo!("#target-key 3/3: fail fast for an agent tool's start")
}

impl LaunchSessions {
    /// The coding agent a CLI session of `kind` runs, settled where it runs: with no `target`,
    /// resolved on this host ([`resolve_session_agent`]); on the target `target` reaches, read from
    /// its spec without a host binary ([`resolve_session_agent_for_target`]) and then asked of the
    /// target ([`require_the_agent_on_the_target`]) — and, for a tmux run there, tmux too
    /// ([`require_tmux_on_the_target`]). A start settles it before its prelude and its
    /// worktree cut, a resume before it re-wires anything.
    pub(crate) async fn agent_to_launch(
        &self,
        kind: CliSessionType,
        target: &Option<Arc<dyn RemoteShell>>,
        in_tmux: bool,
    ) -> Result<CliSessionAgent, Status> {
        let Some(shell) = target else {
            return resolve_session_agent(&self.coding_agents, kind);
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
#[path = "target_start_agent_tests.rs"]
mod tests;
