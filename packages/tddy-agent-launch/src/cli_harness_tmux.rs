//! Running cursor-cli and the registered CLI harnesses (opencode, muse, warp) inside tmux
//! (`#tmux-agent` 3/3, docs/ft/daemon/cursor-cli-session.md § tmux mode and its siblings).
//!
//! The same shape as [`crate::claude_cli_tmux`] — the agent runs in a tmux session of its own as
//! the session's OS user, the main terminal is a client attached to it, the pid recorded is the
//! pane's — for a harness whose argv the caller has already built (the registry's, plus a route's
//! arguments; cursor's chat-id argv). A harness with an exit hook runs it on the *agent's* exit
//! with the pane's final screen (`remain-on-exit`), never on a client's.
//!
//! After a daemon restart the main terminal is re-attached lazily, on the first stream
//! ([`reattach_recorded_harness`]), and the exit hook is watched again from then on.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use tddy_cli_sessions::cli_session_manager::pty_handle::PtyHandle;
use tddy_cli_sessions::cli_session_manager::{
    exit_hook_capture, CliSessionManager, ExitHook, MainExit,
};
use tddy_cli_sessions::tmux::{
    agent_tmux_session_name, capture_final_screen, kill_tmux_session, kill_tmux_session_logged,
    pane_pid, pane_pid_and_start, pane_state, start_agent_tmux_session,
    start_agent_tmux_session_via_shell, PaneState,
};
use tddy_rpc::Status;

use crate::claude_cli_tmux::in_tmux_blocking;
pub use crate::claude_cli_tmux::TmuxLaunched;
use crate::cli_resume_token::resume_token_recorder;

/// What a tmux-run harness is launched with.
pub struct HarnessTmuxLaunch<'a> {
    pub os_user: &'a str,
    pub session_id: &'a str,
    pub worktree_path: PathBuf,
    /// The session's directory, which holds the pane's environment file.
    pub session_dir: PathBuf,
    /// The main terminal's kind: the session type (`cursor-cli`, `warp-cli`, ...).
    pub kind: &'a str,
    /// The harness's complete argv, binary first.
    pub argv: Vec<String>,
    /// Set on the tmux *pane*, through a `0600` file under `session_dir` the pane sources and
    /// deletes (`tddy_cli_sessions::tmux::pane_env`): a pane inherits the tmux server's
    /// environment, not the client's, and no value may go on an argv.
    pub env: Vec<(String, String)>,
    /// Run when the agent exits, with the pane's final screen. Its presence sets `remain-on-exit`.
    pub on_exit: Option<ExitHook>,
    /// The session's user's shell on a supervised host
    /// (`conversation::session_user_shell`): the pane's environment file is then written as that
    /// user, where they can read it, instead of in `session_dir` and given to them. `None`: this
    /// daemon writes it itself.
    pub as_user: Option<Arc<dyn tddy_remote_shell::RemoteShell>>,
}

/// Start the harness in a new tmux session for `launch.session_id` and attach the session's main
/// terminal to it; with `on_exit`, the hook source is registered
/// ([`CliSessionManager::run_exit_hook_on_agent_exit`]).
pub async fn start_harness_in_tmux(
    manager: &CliSessionManager,
    launch: HarnessTmuxLaunch<'_>,
) -> Result<TmuxLaunched, Status> {
    let HarnessTmuxLaunch {
        os_user,
        session_id,
        worktree_path,
        session_dir,
        kind,
        argv,
        env,
        on_exit,
        as_user,
    } = launch;
    let name = agent_tmux_session_name(session_id);
    let remain_on_exit = on_exit.is_some();
    let roster_dir = session_dir.clone();
    let pane_pid = match as_user {
        // The user writes the pane's environment where they can read it; this daemon may not
        // hand a file of its own to them. The tmux calls themselves are brokered as the user.
        Some(shell) => start_agent_tmux_session_via_shell(
            shell.as_ref(),
            os_user,
            &name,
            &worktree_path,
            &env,
            &argv,
            remain_on_exit,
        )
        .await
        .map_err(|e| Status::internal(format!("failed to spawn {kind}: {e}")))?,
        None => {
            let (os_user_owned, name_owned, worktree) =
                (os_user.to_string(), name.clone(), worktree_path.clone());
            in_tmux_blocking(move || {
                start_agent_tmux_session(
                    &os_user_owned,
                    &name_owned,
                    &worktree,
                    &session_dir,
                    &env,
                    &argv,
                    remain_on_exit,
                )
            })
            .await?
            .map_err(|e| Status::internal(format!("failed to spawn {kind}: {e}")))?
        }
    };
    let main = StartedMain {
        session_id,
        worktree_path,
        os_user,
        kind,
        roster_dir: &roster_dir,
    };
    let handle = attach_and_record_main(manager, main, &name).await?;
    if let Some(on_exit) = on_exit {
        manager.run_exit_hook_on_agent_exit(session_id, os_user, &name, on_exit);
    }
    Ok(TmuxLaunched {
        handle,
        pane_pid,
        tmux_session: name,
    })
}

/// The main terminal of a harness just started in tmux.
struct StartedMain<'a> {
    session_id: &'a str,
    worktree_path: PathBuf,
    os_user: &'a str,
    kind: &'a str,
    /// The session's directory, whose tab roster records the main's tmux run.
    roster_dir: &'a Path,
}

/// Attach the main terminal to the tmux session `name` the harness runs in, and record the main's
/// tmux run in the session's tab roster. Either step failing stops the tmux session: the agent
/// must not outlive a start that failed, since nothing records it and nothing could stop it later.
async fn attach_and_record_main(
    manager: &CliSessionManager,
    main: StartedMain<'_>,
    name: &str,
) -> Result<Arc<PtyHandle>, Status> {
    let StartedMain {
        session_id,
        worktree_path,
        os_user,
        kind,
        roster_dir,
    } = main;
    let handle = match manager
        .attach_main_to_tmux(session_id, worktree_path, os_user, kind, name)
        .await
    {
        Ok(handle) => handle,
        Err(error) => {
            kill_tmux_session_logged(os_user, name, "a start that failed").await;
            return Err(Status::internal(format!(
                "failed to attach the main terminal to tmux session {name:?}: {error}"
            )));
        }
    };
    let start = in_tmux_blocking({
        let (user, session) = (os_user.to_string(), name.to_string());
        move || pane_pid_and_start(&user, &session)
    })
    .await?
    .map(|(_pid, start)| start);
    // An agent whose start cannot be read is recorded without one: a delete then checks the start
    // it reads before the kill. The failure is logged, not hidden.
    let start = match start {
        Ok(start) => Some(start),
        Err(error) => {
            log::warn!(
                "the start of tmux session {name:?}'s agent could not be read, so it is recorded without one: {error}"
            );
            None
        }
    };
    if let Err(error) =
        crate::tmux_main_roster::record_tmux_main(manager, roster_dir, kind, name, os_user, start)
            .await
    {
        // An unrecorded main could not be re-attached by the next daemon.
        kill_tmux_session_logged(os_user, name, "a start that failed").await;
        return Err(Status::internal(format!(
            "failed to record the main terminal's tmux run: {error:#}"
        )));
    }
    Ok(handle)
}

/// Resume a tmux-run harness session: re-attach to its tmux session while the agent runs
/// (`CliSessionManager::reattach_main`), else start the harness afresh with the harness's resume
/// argv (`launch.argv`). A pane whose agent has exited is not re-attached: no daemon watched it end,
/// so it is ended and the resume starts afresh. A re-attach-only resume (`#live-truth` 2/5)
/// refuses instead of starting afresh, so the mode never relaunches the agent.
pub async fn resume_harness_in_tmux(
    manager: &CliSessionManager,
    launch: HarnessTmuxLaunch<'_>,
    reattach_only: bool,
) -> Result<TmuxLaunched, Status> {
    let name = agent_tmux_session_name(launch.session_id);
    let state = probe_pane_state(launch.os_user, &name).await?;
    match state {
        PaneState::Running => {
            let running = RunningHarness {
                os_user: launch.os_user,
                session_id: launch.session_id,
                worktree_path: launch.worktree_path,
                kind: launch.kind,
            };
            reattach_running_harness(manager, running, launch.on_exit, name).await
        }
        PaneState::Exited | PaneState::SessionGone => {
            if reattach_only {
                let why = match state {
                    PaneState::Exited => format!(
                        "the agent of tmux session {name:?} has exited: a re-attach-only resume re-attaches a living tmux session and launches no agent"
                    ),
                    _ => format!(
                        "the tmux session is gone (tmux session {name:?}): a re-attach-only resume re-attaches a living tmux session and launches no agent"
                    ),
                };
                return Err(Status::failed_precondition(why));
            }
            if state == PaneState::Exited {
                log::warn!(
                    target: "tddy_daemon::claude_cli_session",
                    "the agent of {} exited while no daemon watched tmux session {name:?}: its exit hook did not run, and the resume starts afresh",
                    launch.session_id
                );
            }
            let (end_user, end_name) = (launch.os_user.to_string(), name.clone());
            in_tmux_blocking(move || kill_tmux_session(&end_user, &end_name))
                .await?
                .map_err(|e| {
                    Status::internal(format!(
                        "could not clear the leftover tmux session {name:?}: {e}"
                    ))
                })?;
            start_harness_in_tmux(manager, launch).await
        }
    }
}

/// A tmux-run harness session whose agent is running, for a re-attach.
struct RunningHarness<'a> {
    os_user: &'a str,
    session_id: &'a str,
    worktree_path: PathBuf,
    /// The main terminal's kind: the session type.
    kind: &'a str,
}

/// Re-attach the main terminal to the running agent of tmux session `name`, re-record its pane's
/// pid, and register the exit hook again: a daemon restart lost the watcher that held it.
async fn reattach_running_harness(
    manager: &CliSessionManager,
    running: RunningHarness<'_>,
    on_exit: Option<ExitHook>,
    name: String,
) -> Result<TmuxLaunched, Status> {
    let RunningHarness {
        os_user,
        session_id,
        worktree_path,
        kind,
    } = running;
    // The pane's pid is read before a client is attached, so a failure to read it leaves nothing
    // attached behind.
    let pid = {
        let (probe_user, probe_name) = (os_user.to_string(), name.clone());
        in_tmux_blocking(move || pane_pid(&probe_user, &probe_name))
            .await?
            .map_err(|e| {
                Status::internal(format!(
                    "could not read the pane of tmux session {name:?}: {e}"
                ))
            })?
    };
    let handle = manager
        .reattach_main(session_id, os_user, &name, worktree_path, kind)
        .await
        .map_err(|e| {
            Status::internal(format!(
                "failed to re-attach the main terminal to tmux session {name:?}: {e}"
            ))
        })?;
    if let Some(on_exit) = on_exit {
        manager.run_exit_hook_on_agent_exit(session_id, os_user, &name, on_exit);
    }
    manager.announce_reattach(
        session_id,
        tddy_cli_sessions::cli_session_manager::ReattachOutcome::Reattached,
    );
    Ok(TmuxLaunched {
        handle,
        pane_pid: pid,
        tmux_session: name,
    })
}

/// A tmux-run harness session (cursor-cli, opencode-cli, muse-cli, warp-cli) as its
/// `.session.yaml` records it, for the lazy re-attach of its main terminal.
pub struct RecordedHarness<'a> {
    pub os_user: &'a str,
    pub session_id: &'a str,
    /// The session type the session recorded, which is the main terminal's kind.
    pub session_type: &'a str,
    pub worktree_path: PathBuf,
    pub session_dir: &'a Path,
}

/// Re-attach the main terminal of a recorded tmux-run harness session whose daemon or client went
/// away — the agent is not relaunched — and watch its agent's exit again, so its exit hook (Warp's
/// resume token) runs even when the agent exits with no client attached. `true` when a main is
/// attached; `false` when there is none to attach: the tmux session is gone, or its agent exited
/// while no daemon watched it, in which case the exit hook runs now on the pane's final screen and
/// ends the tmux session.
pub async fn reattach_recorded_harness(
    manager: &CliSessionManager,
    agents: Option<&crate::spec_launch::HostCodingAgents>,
    recorded: RecordedHarness<'_>,
) -> Result<bool, Status> {
    let RecordedHarness {
        os_user,
        session_id,
        session_type,
        worktree_path,
        session_dir,
    } = recorded;
    let name = agent_tmux_session_name(session_id);
    let state = probe_pane_state(os_user, &name).await?;
    let on_exit = recorded_exit_hook(agents, session_type, session_dir)?;
    match (state, on_exit) {
        (PaneState::Running, on_exit) => {
            let running = RunningHarness {
                os_user,
                session_id,
                worktree_path,
                kind: session_type,
            };
            reattach_running_harness(manager, running, on_exit, name).await?;
            Ok(true)
        }
        (PaneState::Exited, Some(on_exit)) => {
            log::info!(
                target: "tddy_daemon::claude_cli_session",
                "the agent of {session_id} exited while no daemon watched tmux session {name:?}: running its exit hook on the final screen"
            );
            manager.run_exit_hook_on_agent_exit(session_id, os_user, &name, on_exit);
            Ok(false)
        }
        // A pane kept without a hook to read it holds nothing anyone needs.
        (PaneState::Exited, None) => {
            let (end_user, end_name) = (os_user.to_string(), name.clone());
            in_tmux_blocking(move || kill_tmux_session(&end_user, &end_name))
                .await?
                .map_err(|e| {
                    Status::internal(format!("could not end tmux session {name:?}: {e}"))
                })?;
            Ok(false)
        }
        (PaneState::SessionGone, _) => Ok(false),
    }
}

/// The exit hook a re-attached harness is watched with — the one its launch registered. A harness
/// whose spec names a resume adapter (opencode, muse, warp) records the resume token its run prints
/// as it exits; an agent resumed by its worktree (claude, cursor) registers none. The session's
/// metadata is already on disk, so the recorder is armed at once.
fn recorded_exit_hook(
    agents: Option<&crate::spec_launch::HostCodingAgents>,
    session_type: &str,
    session_dir: &Path,
) -> Result<Option<ExitHook>, Status> {
    let adapter = crate::harness_from_spec::recorded_resume_token_adapter(agents, session_type)?;
    let (hook, arm) = resume_token_recorder(session_dir.to_path_buf(), adapter);
    arm.arm();
    Ok(hook)
}

/// Run the exit hook of a tmux-run harness whose agent exited while no daemon watched it, on the
/// final screen its kept pane holds, then end its tmux session — what a Resume does before it reads
/// the recorded resume token, so it continues the conversation that run printed. Nothing for a
/// running agent, a gone tmux session or a harness with no exit hook.
pub(crate) async fn settle_unwatched_agent_exit(
    manager: &CliSessionManager,
    agents: Option<&crate::spec_launch::HostCodingAgents>,
    os_user: &str,
    session_id: &str,
    session_type: &str,
    session_dir: &Path,
) -> Result<(), Status> {
    let Some(on_exit) = recorded_exit_hook(agents, session_type, session_dir)? else {
        return Ok(());
    };
    let name = agent_tmux_session_name(session_id);
    if probe_pane_state(os_user, &name).await? != PaneState::Exited {
        return Ok(());
    }
    // A watcher of this daemon that saw the same exit has run, or is running, the same hook.
    manager.exit_hook_settled(session_id).await;
    let (read_user, read_name) = (os_user.to_string(), name.clone());
    let capture = in_tmux_blocking(move || {
        exit_hook_capture(MainExit::AgentEnded, || {
            capture_final_screen(&read_user, &read_name)
        })
    })
    .await?;
    if let Some(capture) = capture {
        on_exit(capture).await;
    }
    let (end_user, end_name) = (os_user.to_string(), name.clone());
    in_tmux_blocking(move || kill_tmux_session(&end_user, &end_name))
        .await?
        .map_err(|e| Status::internal(format!("could not end tmux session {name:?}: {e}")))
}

/// The state of the agent pane of `os_user`'s tmux session `name`, probed on the blocking pool.
async fn probe_pane_state(os_user: &str, name: &str) -> Result<PaneState, Status> {
    let (probe_user, probe_name) = (os_user.to_string(), name.to_string());
    in_tmux_blocking(move || pane_state(&probe_user, &probe_name))
        .await?
        .map_err(|e| {
            Status::internal(format!(
                "could not read the pane of tmux session {name:?}: {e}"
            ))
        })
}

/// The agent pane of a host tmux-run session's recorded tmux session, probed on the blocking
/// pool — the probe a resume decides its re-attach step and its re-attach-only refusal from
/// (`#live-truth` 2/5).
pub(crate) async fn recorded_host_tmux_agent_state(
    os_user: &str,
    session_id: &str,
) -> Result<PaneState, Status> {
    probe_pane_state(os_user, &agent_tmux_session_name(session_id)).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt as _;
    use tddy_remote_shell::{ExecOutput, InMemoryShell};

    /// The session's user's shell on a supervised host. It stops the start at the pane's
    /// environment file, so no tmux runs in a test: what matters is who writes that file.
    fn the_users_shell_refusing_the_pane_environment() -> InMemoryShell {
        let shell = InMemoryShell::new("os-user");
        shell.answers_when(|request| {
            request
                .command
                .contains("tddy-pane-env")
                .then(|| ExecOutput::exited(1, ""))
        });
        shell
    }

    /// The daemon's directory for the session, which it cannot hand to another user: on a
    /// supervised host the daemon may not `chown`. Read-only here, so any write into it fails.
    fn a_session_directory_the_daemon_cannot_give_away(root: &Path) -> PathBuf {
        let session_dir = root.join("sessions").join("session-3");
        std::fs::create_dir_all(&session_dir).unwrap();
        std::fs::set_permissions(&session_dir, std::fs::Permissions::from_mode(0o500)).unwrap();
        session_dir
    }

    fn this_os_user() -> String {
        tddy_daemon_kernel::privilege_drop::EffectiveIdentity::current().name
    }

    #[tokio::test]
    async fn a_supervised_tmux_runs_agent_has_its_pane_environment_written_by_the_sessions_user() {
        // Given a supervised host's tmux-run start, with the session user's shell
        let root = tempfile::tempdir().unwrap();
        let session_dir = a_session_directory_the_daemon_cannot_give_away(root.path());
        let users_shell = the_users_shell_refusing_the_pane_environment();
        let os_user = this_os_user();
        let launch = HarnessTmuxLaunch {
            os_user: &os_user,
            session_id: "session-3",
            worktree_path: root.path().to_path_buf(),
            session_dir: session_dir.clone(),
            kind: "cursor-cli",
            argv: vec!["/home/mantas/.local/bin/agent".to_string()],
            env: vec![("CURSOR_API_KEY".to_string(), "k".to_string())],
            on_exit: None,
            as_user: Some(Arc::new(users_shell.clone())),
        };

        // When the harness is started in tmux
        let _ = start_harness_in_tmux(&CliSessionManager::new(), launch).await;

        // Then its pane environment was written by the user, through their shell, and nothing
        // was put in the daemon's session directory
        let written_by_the_user = users_shell
            .commands_run()
            .iter()
            .filter(|command| command.contains("tddy-pane-env"))
            .count();
        assert_eq!(
            (
                written_by_the_user,
                std::fs::read_dir(&session_dir).unwrap().count()
            ),
            (1, 0)
        );
    }
}
