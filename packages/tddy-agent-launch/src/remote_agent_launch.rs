//! Launching a session's agent on its **target**: a machine the daemon reaches through the
//! remote-shell port ([`tddy_remote_shell::RemoteShell`]), with no tddy software on it.
//!
//! The session stays an ordinary local one whose PTY child is the transport's client. The local PTY
//! runs [`RemoteShell::interactive`] over [`remote_agent_command`], in the session's own directory;
//! the agent's whole environment travels inside that command, because a remote shell forwards none.
//! The command records the agent's pid on the target before it `exec`s the agent, so once the agent
//! has outlived its startup window the session pointer there can name the agent as its owner.
//!
//! PRD: docs/ft/daemon/1-WIP/PRD-2026-11-15-remote-shell-ssh-agent-launch.md.

mod agent_probe;
mod launch_call;
mod session_files;
mod startup;
mod tab_launch_status;
mod target;
mod target_agent_tab;
mod target_tab;
mod target_tmux_location;
mod target_tmux_tab;

use std::fmt;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use tddy_actions::tool::TemplateParams;
use tddy_cli_sessions::cli_session_manager::pty_handle::PtyHandle;
use tddy_cli_sessions::cli_session_manager::ExitHook;
use tddy_coding_agent_specs::slots::RenderedSlots;
use tddy_core::session_pointer::{SessionPointer, SessionPointerOwner};
use tddy_core::ssh_exec::shell_single_quote;
#[cfg(test)]
use tddy_core::SessionTarget;
use tddy_remote_shell::{InteractiveCall, InteractiveExit, RemoteShell, RemoteShellError};

use crate::cli_session_pointer::{
    record_remote_owner_from, target_session_pointer_path, PlacedSessionPointer, PointerHost,
    RemoteAgentPid,
};
use crate::remote_agent_launch::launch_call::{settle_launch_call, LaunchJudged};
use crate::remote_agent_launch::startup::settled_last_output;
use crate::remote_agent_launch::startup::wait_for_agent_start;
use crate::remote_agent_launch::startup::AgentStart;
use crate::remote_agent_launch::startup::{exits_during_startup, StartupJudgement};
use crate::spec_launch::{HostAgent, HostPtySession, SpecLaunchError};

/// Where the remote command records a session's agent's pid, relative to the session's worktree on
/// the target: what a caller that stops the agent there reads.
pub use crate::cli_session_pointer::remote_agent_pid_file;
pub use crate::remote_agent_launch::agent_probe::{probe_agent_on_target, probe_tmux_on_target};
use crate::remote_agent_launch::session_files::plan_the_launch;
use crate::remote_agent_launch::session_files::write_rendered_session_files;
use crate::remote_agent_launch::session_files::SessionFilesPlace;
pub use crate::remote_agent_launch::tab_launch_status::tab_launch_status;
pub(crate) use crate::remote_agent_launch::target::target_config_host;
pub use crate::remote_agent_launch::target::{
    proto_of_session_target, session_target_of_proto, shell_for_target, TargetError,
};
pub use crate::remote_agent_launch::target_agent_tab::{
    launch_agent_tab_on_target, TargetAgentTab,
};
pub use crate::remote_agent_launch::target_tab::{
    launch_tab_on_target, target_shell_tab_command, TargetTab,
};
pub use crate::remote_agent_launch::target_tmux_location::{tmux_location_of, TargetTmux};
pub use crate::remote_agent_launch::target_tmux_tab::{
    enable_target_tmux_clipboard, enable_target_tmux_clipboard_logged,
    end_target_tmux_session_named, forwarded_agent_link, launch_tmux_tab_on_target,
    list_target_tmux_sessions, target_tmux_attach_command, target_tmux_session_lives,
    target_tmux_tab_command, with_forwarded_agent_link,
};
pub(crate) use crate::remote_agent_launch::target_tmux_tab::{
    target_tddy_tmux_session_fragment, wait_for_dropped_clients_fragment, DROPPED_CLIENT_WAIT_POLLS,
};

/// The base set of the agent's environment on a target, expanded by the target's own login shell:
/// its `HOME`, `PATH` and `TMPDIR`, and the ssh agent socket a forwarded one left it
/// (`SSH_AUTH_SOCK`, only when it is set and non-empty — `env -i` would otherwise wipe it, and
/// the agent's git over SSH would have no keys to authenticate with), never the daemon host's.
const TARGET_BASE_ENV: &str = r#"HOME="$HOME" PATH="$PATH" TMPDIR="${TMPDIR:-/tmp}" ${SSH_AUTH_SOCK:+SSH_AUTH_SOCK="$SSH_AUTH_SOCK"}"#;

/// `argv` run through the target's login shell under `env -i`: the target expands its own base
/// set ([`TARGET_BASE_ENV`]), the agent is told the terminal it draws on
/// ([`tddy_pty::terminal_variables::TERMINAL_VARIABLES`] — the one the daemon's PTY emulates, as a local agent
/// is told; `env -i` would otherwise leave it none, and an agent with no `TERM` draws without
/// colour), then exactly `env`, then the agent is found by `argv[0]` on the target's `PATH`.
///
/// A launch `PATH` (the session `bin` directory a session-pointer launch prepends) keeps its
/// entries first, with the target login's own `PATH` behind them — replacing it would strand the
/// agent without the directories its bare command resolves through:
///
/// ```text
/// exec "${SHELL:-/bin/sh}" -lc 'exec env -i HOME="$HOME" PATH="$PATH" TMPDIR="${TMPDIR:-/tmp}" ${SSH_AUTH_SOCK:+SSH_AUTH_SOCK="$SSH_AUTH_SOCK"} TERM='\''xterm-256color'\'' COLORTERM='\''truecolor'\'' K='\''V'\'' PATH='\''<bin>'\''"$PATH" … '\''<agent>'\'' …'
/// ```
pub fn target_login_exec(argv: &[String], env: &[(String, String)]) -> String {
    let mut inner = format!("exec env -i {TARGET_BASE_ENV}");
    for (name, value) in tddy_pty::terminal_variables::TERMINAL_VARIABLES {
        inner.push_str(&format!(" {name}={}", shell_single_quote(value)));
    }
    for (name, value) in env {
        if name == "PATH" {
            inner.push_str(&format!(" PATH={}:\"$PATH\"", shell_single_quote(value)));
        } else {
            inner.push_str(&format!(" {name}={}", shell_single_quote(value)));
        }
    }
    for argument in argv {
        inner.push_str(&format!(" {}", shell_single_quote(argument)));
    }
    format!(
        "exec \"${{SHELL:-/bin/sh}}\" -lc '{}'",
        inner.replace('\'', "'\\''")
    )
}

/// `argv` run on a target in `worktree`, by [`target_login_exec`]:
/// `cd '<worktree>' && <login exec>`. What a one-shot of the target's own agent (a chat mint) runs.
pub fn target_agent_one_shot(worktree: &Path, argv: &[String], env: &[(String, String)]) -> String {
    format!(
        "cd {} && {}",
        shell_single_quote(&worktree.to_string_lossy()),
        target_login_exec(argv, env)
    )
}

/// The one shell command that starts `session_id`'s agent on a target: enter `worktree`, write the
/// shell's own pid to its [`remote_agent_pid_file`] there (`.tddy/agents/<session id>.pid`, so
/// agents sharing a worktree never overwrite each other's), then `exec` the target's login shell,
/// which `exec`s `argv`
/// under `env -i` with the target's own `HOME`, `PATH` and `TMPDIR`, its forwarded ssh agent
/// socket (`SSH_AUTH_SOCK`, when the target's login holds one) and exactly `env` — so the
/// recorded pid is the agent's, and the agent sees nothing of the remote login's other variables:
///
/// ```text
/// cd '<worktree>' && mkdir -p .tddy/agents && printf %s "$$" > '.tddy/agents/<session id>.pid' && <target_login_exec>
/// ```
///
/// Every path, value and argument is single-quoted for a POSIX shell. `argv[0]` is the agent's
/// bare command, which the target's login `PATH` resolves.
pub fn remote_agent_command(
    worktree: &Path,
    session_id: &str,
    argv: &[String],
    env: &[(String, String)],
) -> String {
    format!(
        "cd {} && mkdir -p .tddy/agents && printf %s \"$$\" > {} && {}",
        shell_single_quote(&worktree.to_string_lossy()),
        shell_single_quote(&remote_agent_pid_file(session_id).to_string_lossy()),
        target_login_exec(argv, env)
    )
}

/// The tmux session `session_id`'s agent runs in on a target: the name a host tmux run uses
/// ([`tddy_cli_sessions::tmux::agent_tmux_session_name`]), `tddy-<session id>`.
pub fn target_tmux_session_name(session_id: &str) -> String {
    tddy_cli_sessions::tmux::agent_tmux_session_name(session_id)
}

/// The one shell command that runs `session_id`'s agent in tmux on a target: enter `worktree`, then
/// the target's login shell first waits for the dropped client
/// ([`wait_for_dropped_clients_fragment`]), then makes the tmux session
/// [`target_tmux_session_name`] the way a target tab does
/// ([`target_tddy_tmux_session_fragment`]) with the agent's [`target_login_exec`] as the
/// window's command — when no session by that name lives (the placeholder window, `history-limit`
/// 10000 and `mouse on` before the agent's pane exists, a living session left exactly as it is),
/// then attaches the client to it with `attach-session`, so a dropped connection leaves the agent
/// running and a later launch re-attaches:
///
/// ```text
/// cd '<worktree>' && exec "${SHELL:-/bin/sh}" -lc 'n=0; while [ -n "$(tmux list-clients …)" ] …; tmux has-session … ; exec tmux -T clipboard attach-session -t '\''=tddy-<id>'\'''
/// ```
///
/// The client announces the clipboard feature (`-T clipboard`), as a host run's does; clipboard
/// forwarding on the session itself is enabled once the agent is known to have started
/// ([`enable_target_tmux_clipboard`]).
///
/// No pid file is written: the agent is the tmux server's child, and the tmux session's name is
/// what names it.
pub fn remote_agent_tmux_command(
    worktree: &Path,
    session_id: &str,
    argv: &[String],
    env: &[(String, String)],
) -> String {
    let name = target_tmux_session_name(session_id);
    let tmux = format!(
        "{}; {}; exec tmux -T clipboard attach-session -t {}",
        wait_for_dropped_clients_fragment(&name, DROPPED_CLIENT_WAIT_POLLS),
        target_tddy_tmux_session_fragment(&name, Some(&target_login_exec(argv, env))),
        shell_single_quote(&format!("={name}")),
    );
    format!(
        "cd {} && {}",
        shell_single_quote(&worktree.to_string_lossy()),
        target_login_run(&tmux)
    )
}

use crate::*;
pub(crate) use login_run::*;

/// Kill the tmux session `session_id`'s agent runs in on the target `shell` reaches
/// (`tmux kill-session -t '=tddy-<id>'`, through the target's login shell). A tmux session — or a
/// tmux server — that is already gone is not an error.
pub async fn end_target_tmux_session(
    shell: &dyn RemoteShell,
    session_id: &str,
) -> Result<(), RemoteLaunchError> {
    end_target_tmux_session_named(shell, &target_tmux_session_name(session_id)).await
}

/// Where and how an agent is launched on a target.
pub struct RemoteLaunch<'a> {
    /// The shell that reaches the target ([`shell_for_target`]).
    pub shell: Arc<dyn RemoteShell>,
    /// The session's worktree on the target: the agent's working directory.
    pub worktree: &'a Path,
    /// The session's directory on this host: the working directory of the local PTY that runs the
    /// transport's client. A file the agent's argv names in it is copied into `worktree`'s `.tddy/`
    /// on the target, and the argument rewritten to that copy.
    pub session_dir: &'a Path,
    /// The session pointer already placed under the target's `$HOME` on the target, when the
    /// launch placed one: rewritten there with the agent as its owner once the agent has started.
    pub pointer: Option<&'a SessionPointer>,
    /// How long the agent must stay up for the launch to count as started. An agent — or a
    /// transport — that exits within it fails the launch with its last output.
    pub startup_window: Duration,
    /// How long the agent may take to record its pid on the target, from the spawn of its
    /// terminal: the transport's connect time (a Coder workspace's is ~10 s) and the remote
    /// command's start. An agent not started within it fails the launch.
    pub start_timeout: Duration,
    /// The session's clone on the target: the repository root `worktree` was cut from. A Claude
    /// start trusts it in the target's `~/.claude.json` ([`crate::target_trust`]); `None` when the
    /// caller does not know it, and nothing is trusted.
    pub clone_root: Option<&'a Path>,
    /// Run the agent in a tmux session of its own on the target
    /// ([`remote_agent_tmux_command`]), named for the session ([`target_tmux_session_name`]):
    /// a dropped connection leaves it running, and a later launch re-attaches to it.
    pub tmux: bool,
    /// Where that tmux session lives, for the main's `TmuxRun`: the client ending is classified
    /// and watched through it (`#target-reconnect` 2/3). `None` names no location — the run is
    /// then not watched, as a non-tmux run is not.
    pub tmux_location: Option<tddy_cli_sessions::tmux_location::SharedTmuxLocation>,
}

/// The clone `worktree` was cut from, when it sits where a target checkout puts a session's
/// worktree: `<clone root>/.worktrees/<session id>`. `None` for a worktree anywhere else — its
/// clone is not known, and a start there trusts nothing.
pub fn clone_root_of_worktree<'a>(worktree: &'a Path, session_id: &str) -> Option<&'a Path> {
    if worktree.file_name()? != session_id {
        return None;
    }
    let worktrees = worktree.parent()?;
    if worktrees.file_name()? != ".worktrees" {
        return None;
    }
    worktrees.parent()
}

/// An agent started on a target.
pub struct RemoteLaunched {
    /// The local PTY whose child is the transport's client: the session's main terminal. Its pid is
    /// the client's, not the agent's.
    pub handle: Arc<PtyHandle>,
    /// The agent on the target — its pid and the target's name for itself — as recorded in the
    /// pointer there. `None` when the launch placed no pointer.
    pub owner: Option<SessionPointerOwner>,
}

/// Why an agent was not started on its target.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RemoteLaunchError {
    /// The agent's spec could not be rendered into a launch.
    Plan(SpecLaunchError),
    /// The remote shell failed: the target is unreachable, did not answer, or a command there
    /// failed.
    Shell(RemoteShellError),
    /// The target's `~/.claude.json` could not be made ready for a Claude start.
    Trust(crate::target_trust::TargetTrustError),
    /// The local PTY for the transport's client could not be spawned.
    Spawn(String),
    /// The agent, or the transport's client, exited within the startup window. `status` is the
    /// client's exit status — the agent's own when the agent ran — and `last_output` what its
    /// terminal showed last.
    ExitedDuringStartup {
        status: Option<i32>,
        last_output: String,
    },
    /// The agent never recorded its pid on the target within the bound, though its terminal is
    /// still running: it never started, so there is no startup window to judge it by.
    AgentNeverStarted { after: Duration },
    /// The agent recorded its pid, but no liveness probe of it was answered within the bound
    /// (the startup window plus the start timeout, from the pid's recording) while its terminal
    /// kept running: the target went silent, and the agent can be judged neither up nor down.
    AgentNeverAnswered { after: Duration },
    /// The target's login shell does not find the agent's bare `command` on its `PATH`
    /// ([`probe_agent_on_target`]): the agent is not installed there, and nothing was started.
    AgentNotOnTarget { command: String },
    /// A tmux run was asked for, and the target's login shell finds no `tmux` on its `PATH`
    /// ([`probe_tmux_on_target`]): nothing was started.
    TmuxNotOnTarget,
}

impl fmt::Display for RemoteLaunchError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Plan(e) => write!(f, "{e}"),
            Self::Shell(e) => write!(f, "{e}"),
            Self::Trust(e) => write!(f, "the target could not be made ready for the agent: {e}"),
            Self::Spawn(message) => write!(f, "failed to spawn the agent's terminal: {message}"),
            Self::ExitedDuringStartup {
                status: Some(status),
                last_output,
            } => write!(
                f,
                "the agent exited with status {status} while starting: {}",
                last_output.trim()
            ),
            Self::ExitedDuringStartup {
                status: None,
                last_output,
            } => write!(
                f,
                "the agent was killed while starting: {}",
                last_output.trim()
            ),
            Self::AgentNeverStarted { after } => write!(
                f,
                "the agent on the target did not record its pid within {after:?}: it never started, though its terminal is still running"
            ),
            Self::AgentNeverAnswered { after } => write!(
                f,
                "the target did not answer a liveness probe of the agent within {after:?}: its terminal is still running, but the agent can not be confirmed alive"
            ),
            Self::AgentNotOnTarget { command } => write!(
                f,
                "the agent `{command}` is not installed on the target: its login shell finds no `{command}` on its PATH"
            ),
            Self::TmuxNotOnTarget => write!(
                f,
                "tmux is not on the target: its login shell finds no `tmux` on its PATH. Pass \
                 run_in_tmux = false to run the agent on the target without tmux"
            ),
        }
    }
}

impl std::error::Error for RemoteLaunchError {}

/// Start `agent` on the target `remote.shell` reaches, in `remote.worktree`, and register the local
/// PTY that is its terminal under `session`.
///
/// The agent's argv is its spec's, rendered as a host launch renders it; its environment is the
/// allow-listed one a host launch computes (`AgentEnvBase::agent_env`: the base set, the spec's
/// `pass_env` values, `run.env` and `session.env`), carried inside [`remote_agent_command`]. The
/// local PTY runs [`RemoteShell::interactive`] over that command in `remote.session_dir`.
///
/// The launch returns once the agent has outlived `remote.startup_window`; by then the agent's pid
/// file is read and removed and `remote.pointer` rewritten on the target with the agent as its
/// owner. An exit inside the window fails the launch and leaves no terminal registered. `on_exit`
/// runs once the client has exited, with its terminal's output.
pub async fn launch_on_target(
    fs: &dyn tddy_fs_contract::Fs,
    agent: &HostAgent,
    params: &TemplateParams,
    slots: &RenderedSlots,
    remote: RemoteLaunch<'_>,
    session: HostPtySession<'_>,
    on_exit: Option<ExitHook>,
) -> Result<RemoteLaunched, RemoteLaunchError> {
    clear_the_agent_pid_file(&remote, session.session_id).await?;

    // The slot files are the target's to hold, so they are taken out before the plan can write
    // them on this host, and written through the port at the paths the agent is told.
    let (slot_files, plan) = plan_the_launch(fs, agent, params, slots, &remote).await?;
    // A file the launch rendered into this session's directory on this host (its appended system
    // prompt) is copied into the worktree's `.tddy/` on the target and its argument rewritten to
    // that copy: the target need not have this host's directory, so no host path reaches it.
    let plan =
        write_rendered_session_files(fs, &SessionFilesPlace::of(&remote), slot_files, plan).await?;
    pre_trust_a_claude_clone(agent, &remote).await?;

    let mut client = client_argv_and_env(agent, &remote, &session, plan);
    let call = client.call.take();
    // A tmux run's main is a client of its tmux session at its location: a dropped transport
    // is classified and watched there, not read as the agent ending (`#target-reconnect` 2/3).
    let tmux_run = if remote.tmux {
        tddy_cli_sessions::cli_session_manager::TmuxRun::with_location(
            Some(&target_tmux_session_name(session.session_id)),
            session.os_user,
            remote.tmux_location.clone(),
        )
    } else {
        tddy_cli_sessions::cli_session_manager::TmuxRun::with_location(None, session.os_user, None)
    };

    let handle = match session
        .manager
        .spawn_rendered_client_main(
            session.session_id,
            tddy_cli_sessions::cli_session_manager::ClientMain {
                session_type: session.session_type.to_string(),
                worktree_path: remote.session_dir.to_path_buf(),
                model: session.model.to_string(),
                argv: client.argv,
                env: client.env,
                os_user: session.os_user.map(str::to_string),
                on_exit,
                exit_code_in_output: client.exit_code_in_output,
                tmux_run,
            },
        )
        .await
    {
        Ok(handle) => handle,
        Err(error) => {
            settle_launch_call(call, LaunchJudged::NeverStarted);
            return Err(RemoteLaunchError::Spawn(error.to_string()));
        }
    };

    // The startup window runs from when the agent is known to have started, not from the PTY
    // spawn: under load the remote shell may not have run the remote command yet when a
    // spawn-counted window elapses, and an agent that exits at once would be judged started.
    // The remote command writes the session's pid file immediately before it execs the agent.
    let in_tmux = remote.tmux;
    let shell = Arc::clone(&remote.shell);
    let session_id = session.session_id;
    let launched = judge_the_start(remote, session, handle).await;
    let judged = match &launched {
        Ok(_) => LaunchJudged::Started,
        Err(RemoteLaunchError::ExitedDuringStartup { status, .. }) => {
            LaunchJudged::ExitedDuringStartup { status: *status }
        }
        Err(RemoteLaunchError::AgentNeverStarted { .. })
        | Err(RemoteLaunchError::AgentNeverAnswered { .. }) => LaunchJudged::NeverStarted,
        // What is left is the owner recording failing after the start was judged: the agent
        // is up and its client keeps running, so the call is attached even though the launch
        // then fails.
        Err(_) => LaunchJudged::Started,
    };
    settle_launch_call(call, judged);
    let launched = launched?;
    if in_tmux {
        // The agent is known to have started, so its tmux session lives; a session that refuses
        // still runs its agent, and the failure is logged, not fatal.
        let name = target_tmux_session_name(session_id);
        enable_target_tmux_clipboard_logged(shell.as_ref(), &name).await;
    }
    Ok(launched)
}

/// The directory `session_id`'s agent pid file is written into, created through the port before
/// any terminal is registered, with no pid left in it from an earlier start of the session: a
/// target that cannot be reached fails here, with the shell's own reason, and leaves no session
/// behind.
async fn clear_the_agent_pid_file(
    remote: &RemoteLaunch<'_>,
    session_id: &str,
) -> Result<(), RemoteLaunchError> {
    let pid_file = remote.worktree.join(remote_agent_pid_file(session_id));
    remote
        .shell
        .exec(tddy_remote_shell::ExecRequest::new(format!(
            "mkdir -p {} && rm -f {}",
            shell_single_quote(&remote.worktree.join(".tddy/agents").to_string_lossy()),
            shell_single_quote(&pid_file.to_string_lossy())
        )))
        .await
        .map_err(RemoteLaunchError::Shell)?
        .success_or_exited()
        .map_err(RemoteLaunchError::Shell)?;
    Ok(())
}

/// A Claude start on a target meets neither the folder-trust nor the project-MCP dialog: the
/// target's `~/.claude.json` records both answers first. Only for a spec whose hooks adapter is
/// Claude's, and only when the caller named the clone root.
async fn pre_trust_a_claude_clone(
    agent: &HostAgent,
    remote: &RemoteLaunch<'_>,
) -> Result<(), RemoteLaunchError> {
    let Some(clone_root) = remote.clone_root else {
        return Ok(());
    };
    if agent.spec.agent.hooks.adapter
        != tddy_coding_agent_specs::slots::hooks::CLAUDE_SETTINGS_LOCAL
    {
        return Ok(());
    }
    crate::target_trust::pre_trust_clone_root(remote.shell.as_ref(), clone_root, remote.worktree)
        .await
        .map(drop)
        .map_err(RemoteLaunchError::Trust)
}

/// The local process that is a target agent's terminal: the transport's client, its environment,
/// and how the agent's status is read from it once it has exited.
struct TransportClient {
    argv: Vec<String>,
    env: Vec<(String, String)>,
    exit_code_in_output: Option<tddy_pty::ExitCodeInOutput>,
    call: Option<InteractiveCall>,
}

fn client_argv_and_env(
    agent: &HostAgent,
    remote: &RemoteLaunch<'_>,
    session: &HostPtySession<'_>,
    plan: crate::spec_launch::HostPtyPlan,
) -> TransportClient {
    let command = remote_command(agent, remote, session, plan);
    client_command(remote, command)
}

fn remote_command(
    agent: &HostAgent,
    remote: &RemoteLaunch<'_>,
    session: &HostPtySession<'_>,
    plan: crate::spec_launch::HostPtyPlan,
) -> String {
    let env: Vec<(String, String)> = plan
        .env
        .into_iter()
        .chain(session.env.iter().cloned())
        .collect();
    // Only what the daemon passes on purpose travels: the spec's `pass_env` values and the launch's
    // own. The base set (`HOME`, `PATH`, `TMPDIR`, the target's forwarded agent socket) is the
    // target's, expanded there.
    let mut passed = agent.spec.passed_env(std::env::vars_os());
    passed.extend(env);
    let env = passed;

    if remote.tmux {
        remote_agent_tmux_command(remote.worktree, session.session_id, &plan.argv, &env)
    } else {
        remote_agent_command(remote.worktree, session.session_id, &plan.argv, &env)
    }
}

/// Where the launch reads the agent's pid on the target: its tmux pane for a tmux run, the pid
/// file its command wrote otherwise.
fn agent_pid_source(remote: &RemoteLaunch<'_>, session_id: &str) -> RemoteAgentPid {
    if remote.tmux {
        RemoteAgentPid::TmuxPane(target_tmux_session_name(session_id))
    } else {
        RemoteAgentPid::File(remote.worktree.join(remote_agent_pid_file(session_id)))
    }
}

fn client_command(remote: &RemoteLaunch<'_>, command: String) -> TransportClient {
    transport_client(remote.shell.as_ref(), &command)
}

/// The transport client of `shell` that runs `command` on its target, as a local process, given
/// this daemon's own environment.
fn transport_client(shell: &dyn RemoteShell, command: &str) -> TransportClient {
    transport_client_from(shell, command, &|name| std::env::var(name).ok())
}

/// [`transport_client`], reading the daemon's environment through `daemon_env`.
///
/// The daemon's `SSH_AUTH_SOCK` is handed to the client only when `shell` forwards the agent
/// (`#target-key` 1/3): a client that does not forward has no use for it. Handing it over anyway
/// would let a transport's own config forward it behind the session's back.
fn transport_client_from(
    shell: &dyn RemoteShell,
    command: &str,
    daemon_env: &dyn Fn(&str) -> Option<String>,
) -> TransportClient {
    let (interactive, call) = shell.interactive_call(command);
    let argv: Vec<String> = interactive
        .argv
        .iter()
        .map(|arg| arg.to_string_lossy().into_owned())
        .collect();
    // The local PTY's child is the transport's client: it carries this daemon's ssh environment
    // (its agent socket) and the `PATH` a bare client (`coder`, `ssh`) is found on — the PTY's
    // environment is otherwise cleared — never the agent's, which already travelled inside the
    // command.
    let mut local_env: Vec<(String, String)> = interactive
        .env
        .iter()
        .map(|(name, value)| {
            (
                name.to_string_lossy().into_owned(),
                value.to_string_lossy().into_owned(),
            )
        })
        .collect();
    for name in ["SSH_AUTH_SOCK", "PATH"] {
        // The daemon's agent socket rides the client only when the shell forwards the agent
        // (`#target-key` 1/3): a client that does not forward has no use for it, and a transport's
        // own config would forward it behind the session's back.
        if name == "SSH_AUTH_SOCK" && !shell.agent_forwarding().is_on() {
            continue;
        }
        if let Some(value) = daemon_env(name) {
            if !value.is_empty() && !local_env.iter().any(|(set, _)| set == name) {
                local_env.push((name.to_string(), value));
            }
        }
    }
    // A client that exits with one code for any failed command (Coder's) names the agent's status
    // in its output; the terminal's status is read from there, so it is the agent's own.
    let exit_code_in_output = match interactive.exit {
        InteractiveExit::ClientStatus => None,
        InteractiveExit::ReportedLast {
            client_code,
            marker,
        } => Some(tddy_pty::ExitCodeInOutput {
            client_code,
            marker: marker.to_string(),
        }),
    };
    TransportClient {
        argv,
        env: local_env,
        exit_code_in_output,
        call,
    }
}

async fn judge_the_start(
    remote: RemoteLaunch<'_>,
    session: HostPtySession<'_>,
    handle: Arc<PtyHandle>,
) -> Result<RemoteLaunched, RemoteLaunchError> {
    let start_bound = remote.start_timeout;
    let agent_pid = match wait_for_agent_start(
        remote.shell.as_ref(),
        &agent_pid_source(&remote, session.session_id),
        &handle,
        start_bound,
    )
    .await
    {
        AgentStart::Started(pid) => Some(pid),
        AgentStart::Exited => None,
        AgentStart::NeverStarted => {
            session.manager.stop_session(session.session_id).await;
            return Err(RemoteLaunchError::AgentNeverStarted { after: start_bound });
        }
    };

    let judgement = exits_during_startup(
        &handle,
        remote.startup_window,
        remote.shell.as_ref(),
        agent_pid,
        start_bound,
    )
    .await;
    if judgement == StartupJudgement::NeverAnswered {
        session.manager.stop_session(session.session_id).await;
        return Err(RemoteLaunchError::AgentNeverAnswered {
            after: remote.startup_window + start_bound,
        });
    }
    if judgement == StartupJudgement::Exited {
        // The output settles first: an agent judged exited by its pid may not have its exit
        // status recorded yet, and settling the capture gives the terminal time to record it.
        let last_output = settled_last_output(&handle).await;
        let status = match handle.task_status() {
            tddy_task::TaskStatus::Completed { exit_code } => exit_code,
            _ => None,
        };
        // The process has ended; removing its registry entry now leaves no terminal behind.
        session.manager.stop_session(session.session_id).await;
        return Err(RemoteLaunchError::ExitedDuringStartup {
            status,
            last_output,
        });
    }

    let owner = recorded_owner(remote, session.session_id).await?;

    Ok(RemoteLaunched { handle, owner })
}

async fn recorded_owner(
    remote: RemoteLaunch<'_>,
    session_id: &str,
) -> Result<Option<SessionPointerOwner>, RemoteLaunchError> {
    let owner = match remote.pointer {
        Some(pointer) => {
            // The pointer the placement wrote: the same target-absolute session-home file.
            let path = target_session_pointer_path(remote.shell.as_ref(), session_id)
                .await
                .map_err(|status| {
                    RemoteLaunchError::Shell(RemoteShellError::Spawn(format!(
                        "the session pointer's owner could not be recorded: {}",
                        status.message()
                    )))
                })?;
            let placed = PlacedSessionPointer {
                path,
                bin_dir: None,
                host: PointerHost::Remote {
                    shell: Arc::clone(&remote.shell),
                },
            };
            Some(
                record_remote_owner_from(&placed, pointer, &agent_pid_source(&remote, session_id))
                    .await
                    .map_err(|status| {
                        RemoteLaunchError::Shell(RemoteShellError::Spawn(format!(
                            "the session pointer's owner could not be recorded: {}",
                            status.message()
                        )))
                    })?,
            )
        }
        None => None,
    };
    Ok(owner)
}

#[cfg(test)]
mod tests {
    use super::*;
    use pretty_assertions::assert_eq;
    use tddy_remote_shell::ShellAddress;

    /// A daemon whose environment holds an ssh agent socket and a `PATH`, and nothing else.
    fn a_daemon_with_an_agent(name: &str) -> Option<String> {
        match name {
            "SSH_AUTH_SOCK" => Some("/private/tmp/launchd-1/Listeners".to_string()),
            "PATH" => Some("/usr/bin:/bin".to_string()),
            _ => None,
        }
    }

    fn the_variable<'a>(client: &'a TransportClient, name: &str) -> Option<&'a str> {
        client
            .env
            .iter()
            .find(|(set, _)| set == name)
            .map(|(_, value)| value.as_str())
    }

    #[test]
    fn the_transport_client_is_not_given_the_daemons_agent_when_the_shell_does_not_forward() {
        // Given a target shell that does not forward the operator's agent
        let shell = tddy_remote_shell::InMemoryShell::new("devbox");

        // When its client is built on a daemon that has an agent
        let client = transport_client_from(&shell, "exec claude", &a_daemon_with_an_agent);

        // Then the client never sees the daemon's agent, while it still finds its own binary
        assert_eq!(the_variable(&client, "SSH_AUTH_SOCK"), None);
        assert_eq!(the_variable(&client, "PATH"), Some("/usr/bin:/bin"));
    }

    #[test]
    fn the_transport_client_is_given_the_daemons_agent_when_the_shell_forwards() {
        // Given a target shell whose session forwards the operator's agent
        let shell = tddy_remote_shell::InMemoryShell::new("devbox");
        shell.forwarding_agent(tddy_remote_shell::AgentForwarding::On);

        // When its client is built
        let client = transport_client_from(&shell, "exec claude", &a_daemon_with_an_agent);

        // Then the client carries the agent it forwards
        assert_eq!(
            the_variable(&client, "SSH_AUTH_SOCK"),
            Some("/private/tmp/launchd-1/Listeners")
        );
    }

    /// A variable the "remote login" holds and the agent must not see.
    const LOGIN_ONLY: &str = "REMOTE_LOGIN_ONLY";

    /// What the target's login has for every command it runs, as `printed_by` sets it.
    const TARGET_HOME: &str = "/home/target";
    const TARGET_PATH: &str = "/usr/bin:/bin";
    const TARGET_TMPDIR: &str = "/target/tmp";

    /// A stand-in for the target's login shell: it is run as `$SHELL -lc <command>`, as the remote
    /// command runs it, and runs the command under the login environment its caller set, so a
    /// test never depends on what this host's own `zsh -l` or `sh -l` reads.
    fn a_login_shell() -> &'static Path {
        static LOGIN_SHELL: std::sync::OnceLock<std::path::PathBuf> = std::sync::OnceLock::new();
        LOGIN_SHELL.get_or_init(|| {
            use std::os::unix::fs::PermissionsExt as _;
            let dir = std::env::temp_dir().join(format!("tddy-login-shell-{}", std::process::id()));
            std::fs::create_dir_all(&dir).expect("a directory for the stand-in login shell");
            let path = dir.join("login-shell");
            // The warm-up guard and the warm-up run: a freshly written executable pays a
            // first-execution scan on macOS, which a launch's timing must not absorb.
            std::fs::write(
                &path,
                "#!/bin/sh\nif [ -n \"$TDDY_FIXTURE_WARMUP\" ]; then exit 0; fi\n\
                 [ \"$1\" = -lc ] || exit 64\nexec /bin/sh -c \"$2\"\n",
            )
            .expect("the stand-in login shell is written");
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755))
                .expect("the stand-in login shell is made executable");
            let warmed = std::process::Command::new(&path)
                .env("TDDY_FIXTURE_WARMUP", "1")
                .output()
                .expect("the stand-in login shell warms up");
            assert!(
                warmed.status.success(),
                "the warm-up of the login shell failed"
            );
            path
        })
    }

    /// What `command` printed when a POSIX shell ran it on this host, as a remote shell would: as
    /// a child of a login that holds [`LOGIN_ONLY`] and the target's `HOME`, `PATH` and `TMPDIR`,
    /// whose shell is [`a_login_shell`].
    fn printed_by(command: &str) -> String {
        let output = std::process::Command::new("/bin/sh")
            .arg("-c")
            .arg(command)
            .env_clear()
            .env("SHELL", a_login_shell())
            .env("HOME", TARGET_HOME)
            .env("PATH", TARGET_PATH)
            .env("TMPDIR", TARGET_TMPDIR)
            .env(LOGIN_ONLY, "leaked")
            .output()
            .expect("a shell runs on this host");
        String::from_utf8_lossy(&output.stdout).into_owned()
    }

    fn strings(words: &[&str]) -> Vec<String> {
        words.iter().map(|word| word.to_string()).collect()
    }

    /// A directory standing for a worktree on the target, by its canonical path.
    fn a_worktree_named(name: &str) -> (tempfile::TempDir, std::path::PathBuf) {
        let dir = tempfile::tempdir().expect("a temp dir");
        let root = std::fs::canonicalize(dir.path()).expect("the temp dir resolves");
        let worktree = root.join(name);
        std::fs::create_dir_all(&worktree).expect("the worktree is created");
        (dir, worktree)
    }

    /// What `printf` prints for `SSH_AUTH_SOCK` inside an agent started by [`target_login_exec`],
    /// run by a real POSIX shell whose own environment carries `ssh_auth_sock` (or not).
    fn the_agents_ssh_auth_sock_given(ssh_auth_sock: Option<&str>) -> String {
        let argv = strings(&["sh", "-c", "printf '[%s]' \"${SSH_AUTH_SOCK-unset}\""]);
        let command = target_login_exec(&argv, &[]);
        let mut shell = std::process::Command::new("/bin/sh");
        shell.arg("-c").arg(&command).env("SHELL", "/bin/sh");
        match ssh_auth_sock {
            Some(socket) => shell.env("SSH_AUTH_SOCK", socket),
            None => shell.env_remove("SSH_AUTH_SOCK"),
        };
        let output = shell.output().expect("/bin/sh runs");
        String::from_utf8_lossy(&output.stdout).into_owned()
    }

    #[test]
    fn the_agent_on_a_target_keeps_the_forwarded_ssh_agent_socket() {
        // Given a target login whose ssh agent was forwarded (`coder ssh --forward-agent`)
        // When the agent is started there under `env -i`
        let seen = the_agents_ssh_auth_sock_given(Some("/tmp/auth-agent1/listener.sock"));

        // Then it still sees the socket, so its git over SSH authenticates with the operator's keys
        assert_eq!(seen, "[/tmp/auth-agent1/listener.sock]");
    }

    #[test]
    fn the_agent_on_a_target_without_an_ssh_agent_has_no_ssh_auth_sock_at_all() {
        // Given a target login with no ssh agent
        // When the agent is started there
        let seen = the_agents_ssh_auth_sock_given(None);

        // Then the variable is unset, not set empty — an empty one is a different (broken) socket
        assert_eq!(seen, "[unset]");
    }

    #[test]
    fn the_remote_command_enters_the_worktree_records_the_pid_and_execs_the_agent_under_its_environment(
    ) {
        // Given the agent's bare command, as a target's own login shell finds it
        let worktree = Path::new("/home/dev/repo/.worktrees/s1");
        let argv = strings(&["claude", "--model", "opus"]);
        let env = [("ANTHROPIC_MODEL".to_string(), "opus".to_string())];

        // When
        let command = remote_agent_command(worktree, "s1", &argv, &env);

        // Then the target's login shell runs `env -i` with the base set expanded there (`HOME`,
        // Then the target's login shell runs `env -i` with the base set expanded there (`HOME`,
        // `PATH`, `TMPDIR`, the forwarded agent socket when the target's login holds one), the
        // terminal the daemon's PTY emulates, then only the explicit environment, then the bare
        // command
        assert_eq!(
            command,
            r#"cd '/home/dev/repo/.worktrees/s1' && mkdir -p .tddy/agents && printf %s "$$" > '.tddy/agents/s1.pid' && exec "${SHELL:-/bin/sh}" -lc 'exec env -i HOME="$HOME" PATH="$PATH" TMPDIR="${TMPDIR:-/tmp}" ${SSH_AUTH_SOCK:+SSH_AUTH_SOCK="$SSH_AUTH_SOCK"} TERM='\''xterm-256color'\'' COLORTERM='\''truecolor'\'' ANTHROPIC_MODEL='\''opus'\'' '\''claude'\'' '\''--model'\'' '\''opus'\'''"#
        );
    }

    #[test]
    fn a_launch_path_is_prepended_to_the_target_login_path_instead_of_replacing_it() {
        // Given the agent's bare command and a launch env carrying the session bin dir
        let argv = strings(&["acme"]);
        let env = [(
            "PATH".to_string(),
            "/home/dev/.tddy/sessions/s1/bin".to_string(),
        )];

        // When
        let command = target_login_exec(&argv, &env);

        // Then the wrapper dir leads, with the target login's own PATH behind it
        // (single quotes arrive `'\''`-escaped in the `-lc` argument, `"$PATH"` does not)
        assert!(
            command.contains(r#"PATH='\''/home/dev/.tddy/sessions/s1/bin'\'':"$PATH""#),
            "{command}"
        );
    }

    #[test]
    fn the_remote_command_quotes_a_worktree_path_with_a_space() {
        // Given a worktree whose path holds a space
        let (_dir, worktree) = a_worktree_named("my repo");
        let argv = strings(&["/bin/pwd", "-P"]);

        // When the command is run by a shell
        let printed = printed_by(&remote_agent_command(&worktree, "s1", &argv, &[]));

        // Then the agent ran in that worktree
        assert_eq!(printed.trim_end(), worktree.to_string_lossy());
    }

    /// Findings: docs/dev/changesets/2026-11-22-coder-target-back-channel.md, problem 6
    /// — on 2026-11-22 the Coder probe's terminal had no colour run at all (`ReadSessionTerminal`
    /// `styles: []` on every row) while the local probe's had them: `env -i` leaves the agent no
    /// `TERM`, so Claude Code renders monochrome. The local route's PTY names its terminal
    /// (`tddy_pty::runtime::set_terminal_variables`); the target's agent must be told the same.
    #[test]
    fn the_agent_on_a_target_is_told_the_terminal_it_draws_on() {
        // Given an agent that prints the terminal it was told it runs in
        let (_dir, worktree) = a_worktree_named("worktree");
        let argv = strings(&["/bin/sh", "-c", r#"printf '%s|%s' "$TERM" "$COLORTERM""#]);

        // When its remote command is run by a shell
        let printed = printed_by(&remote_agent_command(&worktree, "s1", &argv, &[]));

        // Then it is the terminal the daemon's PTY emulates, colours included
        assert_eq!(printed, "xterm-256color|truecolor");
    }

    #[test]
    fn an_environment_value_with_a_quote_survives_the_remote_shell() {
        // Given a value holding both quotes, a variable reference and a command separator
        let (_dir, worktree) = a_worktree_named("worktree");
        let value = r#"it's "5 o'clock" in $HOME; echo `id`"#;
        let argv = strings(&["/bin/sh", "-c", r#"printf %s "$GREETING""#]);
        let env = [("GREETING".to_string(), value.to_string())];

        // When the command is run by a shell
        let printed = printed_by(&remote_agent_command(&worktree, "s1", &argv, &env));

        // Then the agent reads the value byte for byte
        assert_eq!(printed, value);
    }

    #[test]
    fn an_argument_with_a_quote_and_a_space_reaches_the_agent_as_one_argument() {
        // Given a prompt holding a quote and spaces
        let (_dir, worktree) = a_worktree_named("worktree");
        let prompt = "fix the user's login; then stop";
        let argv = strings(&[
            "/bin/sh",
            "-c",
            r#"printf '%s|' "$@""#,
            "agent",
            "--prompt",
            prompt,
        ]);

        // When the command is run by a shell
        let printed = printed_by(&remote_agent_command(&worktree, "s1", &argv, &[]));

        // Then
        assert_eq!(printed, format!("--prompt|{prompt}|"));
    }

    #[test]
    fn the_agent_sees_the_targets_base_set_and_only_the_environment_the_command_carries() {
        // Given a login that holds a variable of its own, and a command carrying one variable
        let (_dir, worktree) = a_worktree_named("worktree");
        let argv = strings(&["/usr/bin/env"]);
        let env = [(
            "ROUTE_BASE_URL".to_string(),
            "https://route.example".to_string(),
        )];

        // When the command is run by a shell
        let printed = printed_by(&remote_agent_command(&worktree, "s1", &argv, &env));
        let mut seen: Vec<&str> = printed.lines().collect();
        seen.sort_unstable();

        // Then the agent has the target's `HOME`, `PATH` and `TMPDIR`, as the target's login
        // shell expanded them, the terminal the daemon's PTY emulates, and the one variable the
        // command carries, and nothing of the login
        assert_eq!(
            seen,
            vec![
                "COLORTERM=truecolor",
                "HOME=/home/target",
                "PATH=/usr/bin:/bin",
                "ROUTE_BASE_URL=https://route.example",
                "TERM=xterm-256color",
                "TMPDIR=/target/tmp",
            ]
        );
    }

    #[test]
    fn the_pid_file_is_written_before_the_agent_replaces_the_shell() {
        // Given an agent that prints its own pid
        let (_dir, worktree) = a_worktree_named("worktree");
        let argv = strings(&["/bin/sh", "-c", r#"printf %s "$$""#]);

        // When the command is run by a shell
        let agent_pid = printed_by(&remote_agent_command(&worktree, "s1", &argv, &[]));
        let recorded =
            std::fs::read_to_string(worktree.join(".tddy/agents/s1.pid")).unwrap_or_default();

        // Then the file holds the agent's pid: the shell that wrote it became the agent
        assert_eq!(
            (recorded.as_str(), recorded.parse::<u32>().is_ok()),
            (agent_pid.as_str(), true)
        );
    }

    #[test]
    fn agents_sharing_a_worktree_each_record_their_own_pid() {
        // Given two sessions' agents started in one worktree, each printing its own pid
        let (_dir, worktree) = a_worktree_named("worktree");
        let argv = strings(&["/bin/sh", "-c", r#"printf %s "$$""#]);

        // When both commands are run by a shell
        let first_pid = printed_by(&remote_agent_command(&worktree, "first", &argv, &[]));
        let second_pid = printed_by(&remote_agent_command(&worktree, "second", &argv, &[]));
        let recorded = |session_id: &str| {
            std::fs::read_to_string(worktree.join(remote_agent_pid_file(session_id)))
                .unwrap_or_default()
        };

        // Then each session's file holds its own agent's pid: the second did not overwrite the first
        assert_ne!(first_pid, second_pid);
        assert_eq!(
            (recorded("first"), recorded("second")),
            (first_pid, second_pid)
        );
    }

    #[test]
    fn an_ssh_target_is_reached_through_an_ssh_shell_on_its_alias() {
        // Given
        let target = SessionTarget::ssh("buildbox");

        // When
        let address = shell_for_target(&target).map(|shell| shell.address());

        // Then
        assert_eq!(address, Ok(ShellAddress::new("ssh", "buildbox")));
    }

    #[test]
    fn an_ssh_target_naming_no_host_is_refused() {
        // Given
        let target = SessionTarget::ssh("  ");

        // When
        let address = shell_for_target(&target).map(|shell| shell.address());

        // Then
        assert_eq!(address, Err(TargetError::NoSshHost));
    }

    #[test]
    fn an_early_exit_reads_as_the_agents_status_and_its_last_output() {
        // Given
        let error = RemoteLaunchError::ExitedDuringStartup {
            status: Some(3),
            last_output: "acme: not logged in\r\n".to_string(),
        };

        // When
        let shown = error.to_string();

        // Then
        assert_eq!(
            shown,
            "the agent exited with status 3 while starting: acme: not logged in"
        );
    }
}
