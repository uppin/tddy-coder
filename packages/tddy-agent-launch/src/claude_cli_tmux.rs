//! The tmux main terminal every CLI agent shares (`#tmux-agent` 1/3,
//! docs/ft/daemon/claude-cli-session.md § tmux mode): the handle a launch returns, the blocking-pool
//! helpers, the liveness probe and the lazy re-attach after a daemon restart.
//!
//! The agent runs in a tmux session of its own, as the session's OS user; the session's main
//! terminal is a tmux client attached to it, and the pid the session records is the pane's process —
//! so liveness, signal and delete act on the agent, not on the client.

use std::path::Path;
use std::sync::Arc;

use tddy_cli_sessions::cli_session_manager::pty_handle::PtyHandle;
use tddy_cli_sessions::cli_session_manager::{CliSessionManager, ReattachOutcome, ReattachSkip};
use tddy_cli_sessions::tmux::{agent_tmux_session_name, tmux_session_alive};
use tddy_rpc::Status;

/// A CLI agent running in tmux, and the main terminal attached to it.
pub struct TmuxLaunched {
    /// The main terminal: a tmux client of [`Self::tmux_session`].
    pub handle: Arc<PtyHandle>,
    /// The pid of the agent's pane process — what the session records as its `pid`.
    pub pane_pid: u32,
    pub tmux_session: String,
}

/// Run a blocking tmux operation off the async executor. Every tmux call spawns a process and
/// waits for it, so none of them may run on the executor's threads.
pub(crate) async fn in_tmux_blocking<T, F>(operation: F) -> Result<T, Status>
where
    T: Send + 'static,
    F: FnOnce() -> T + Send + 'static,
{
    tokio::task::spawn_blocking(operation)
        .await
        .map_err(|e| Status::internal(format!("tmux task did not finish: {e}")))
}

/// Whether the tmux session of `session_id`'s agent is alive for `os_user`, probed on the blocking
/// pool.
pub async fn agent_tmux_session_is_alive(os_user: &str, session_id: &str) -> Result<bool, Status> {
    let (os_user, name) = (os_user.to_string(), agent_tmux_session_name(session_id));
    in_tmux_blocking(move || tmux_session_alive(&os_user, &name)).await
}

/// Re-attach `session_id`'s main terminal from what its session directory records, when the session
/// ran in tmux and its tmux session is alive — the lazy re-attach a first stream triggers after a
/// daemon restart or a client's exit — through [`crate::cli_harness_tmux::reattach_recorded_harness`],
/// and register its main recording as a start registers it. [`ReattachOutcome::Skipped`], naming why,
/// when the record is unreadable, the session did not run in tmux, its tmux session is gone, its
/// agent has exited or the attach failed (logged); nothing is relaunched.
///
/// Which agent the record is re-attached as is read from `agents` — the coding agents this daemon
/// installed, the source every start and resume reads — through its recorded session type alone
/// (`#agent-tools 17/19`): a record without one is skipped with a warning, never re-attached as a
/// default agent, and a host with no coding agents (`None`) re-attaches nothing (logged as the
/// `FAILED_PRECONDITION` a start would be refused with). `tddy_data_dir` is only where the session's
/// record lives.
pub async fn reattach_recorded_main(
    fs: &std::sync::Arc<dyn tddy_fs_contract::Fs>,
    manager: &CliSessionManager,
    agents: Option<&crate::spec_launch::HostCodingAgents>,
    tddy_data_dir: &Path,
    os_user: &str,
    session_id: &str,
    shells: &Arc<dyn crate::tab_target_shell::TabTargetShell>,
) -> ReattachOutcome {
    log::debug!(
        target: "tddy_daemon::claude_cli_session",
        "re-attach of {session_id}: considering its recorded main"
    );
    match reattach_when_recorded(
        fs,
        manager,
        agents,
        tddy_data_dir,
        os_user,
        session_id,
        shells,
    )
    .await
    {
        Ok(()) => ReattachOutcome::Reattached,
        Err(skip) => ReattachOutcome::Skipped(skip),
    }
}

/// [`reattach_recorded_main`]'s steps, each refusal the [`ReattachSkip`] that names why nothing was
/// attached.
async fn reattach_when_recorded(
    fs: &std::sync::Arc<dyn tddy_fs_contract::Fs>,
    manager: &CliSessionManager,
    agents: Option<&crate::spec_launch::HostCodingAgents>,
    tddy_data_dir: &Path,
    os_user: &str,
    session_id: &str,
    shells: &Arc<dyn crate::tab_target_shell::TabTargetShell>,
) -> Result<(), ReattachSkip> {
    use tddy_core::session_lifecycle::{unified_session_dir_path, validate_session_id_segment};
    validate_session_id_segment(session_id).map_err(|_| ReattachSkip::InvalidSessionId)?;
    let session_dir = unified_session_dir_path(tddy_data_dir, session_id);
    // An ended or closed session is never re-attached: its records say its agent is gone, so
    // nothing is probed and nothing is attached (`#live-truth` 1/5).
    if let Some(skip) = skip_of_records(&**fs, &session_dir) {
        return Err(skip);
    }
    let meta = tddy_core::read_session_metadata_on(&**fs, &session_dir)
        .map_err(|_| ReattachSkip::UnreadableRecord)?;
    match crate::tmux_main_roster::main_ran_in_tmux(&**fs, &session_dir, &meta) {
        Ok(true) => {}
        Ok(false) => return Err(ReattachSkip::NotTmuxRun),
        Err(error) => {
            log::warn!(
                target: "tddy_daemon::claude_cli_session",
                "the tab roster of {session_id} cannot be read, so its main is not re-attached: {error:#}"
            );
            return Err(ReattachSkip::UnreadableRecord);
        }
    }
    // A target session's tmux lives on its target: resolve its location from the record and
    // attach there — never probe this host's tmux for it (`#target-reconnect` 2/3).
    if meta.target.is_some() {
        return reattach_target_main(
            &**fs,
            manager,
            agents,
            tddy_data_dir,
            RecordedMain {
                session_dir: &session_dir,
                meta: &meta,
                session_id,
            },
            shells,
        )
        .await;
    }
    require_live_tmux_session(os_user, session_id).await?;
    let worktree_path =
        tddy_changeset_api::api::session_metadata::repo_root_for_session(&**fs, &session_dir)
            .unwrap_or_else(|| session_dir.clone());
    let kind = recorded_cli_agent(agents, meta.session_type.as_deref(), session_id)?;
    let recorded = crate::cli_harness_tmux::RecordedHarness {
        os_user,
        session_id,
        session_type: kind.name,
        worktree_path,
        session_dir: &session_dir,
    };
    match crate::cli_harness_tmux::reattach_recorded_harness(fs, manager, agents, recorded).await {
        Ok(true) => {
            crate::claude_cli_spawn::record_main_terminal(manager, tddy_data_dir, session_id).await;
            Ok(())
        }
        Ok(false) => Err(ReattachSkip::AttachFailed),
        Err(error) => {
            log::warn!(
                target: "tddy_daemon::claude_cli_session",
                "could not re-attach the main terminal of {session_id}: {}",
                error.message()
            );
            Err(ReattachSkip::AttachFailed)
        }
    }
}

/// The recorded session whose main terminal a re-attach looks for.
struct RecordedMain<'a> {
    session_dir: &'a Path,
    meta: &'a tddy_core::SessionMetadata,
    session_id: &'a str,
}

/// Re-attach the main of a target session: resolve its location from its record, probe the
/// tmux session **there**, and attach a new transport client to it — attach only, so nothing
/// is relaunched (`#target-reconnect` 2/3, D2). The hook-log follower is not started here: the
/// daemon's main re-attach starts it after every successful re-attach of a target main, since a
/// restarted daemon has none and a client exit whose target could not be asked stops it.
async fn reattach_target_main(
    fs: &dyn tddy_fs_contract::Fs,
    manager: &CliSessionManager,
    agents: Option<&crate::spec_launch::HostCodingAgents>,
    tddy_data_dir: &Path,
    recorded: RecordedMain<'_>,
    shells: &Arc<dyn crate::tab_target_shell::TabTargetShell>,
) -> Result<(), ReattachSkip> {
    let RecordedMain {
        session_dir,
        meta,
        session_id,
    } = recorded;
    let location = crate::remote_agent_launch::tmux_location_of(fs, session_dir, "", shells)?;
    let name = meta
        .tmux_session
        .clone()
        .unwrap_or_else(|| agent_tmux_session_name(session_id));
    match location.session_lives(&name).await {
        Ok(true) => {}
        Ok(false) => return Err(ReattachSkip::TmuxSessionGone),
        Err(error) => return Err(ReattachSkip::TargetUnreachable(error.reason)),
    }
    let kind = recorded_cli_agent(agents, meta.session_type.as_deref(), session_id)?;
    manager
        .reattach_terminal_at_location(
            session_id,
            tddy_cli_sessions::cli_session_manager::MAIN_TERMINAL_ID,
            kind.name,
            session_dir.to_path_buf(),
            location,
            &name,
        )
        .await
        .map_err(|error| {
            log::warn!(
                target: "tddy_daemon::claude_cli_session",
                "could not re-attach the main terminal of {session_id} on its target: {error}"
            );
            ReattachSkip::AttachFailed
        })?;
    crate::claude_cli_spawn::record_main_terminal(manager, tddy_data_dir, session_id).await;
    Ok(())
}

/// The re-attach skip `session_dir`'s own records name — its agent's end, then its close — and
/// `None` for a session neither records, which re-attaches as before the record existed.
fn skip_of_records(fs: &dyn tddy_fs_contract::Fs, session_dir: &Path) -> Option<ReattachSkip> {
    if matches!(
        tddy_core::agent_run_record::agent_run_on(fs, session_dir),
        Some(tddy_core::agent_run_record::AgentRun::Ended { .. })
    ) {
        return Some(ReattachSkip::AgentEnded);
    }
    tddy_worktree_service_rules::removed_marker::worktree_removal_recorded_on(fs, session_dir)
        .then_some(ReattachSkip::Closed)
}

/// Whether `session_id`'s agent still runs in its tmux session; the skip that says why not.
async fn require_live_tmux_session(os_user: &str, session_id: &str) -> Result<(), ReattachSkip> {
    match agent_tmux_session_is_alive(os_user, session_id).await {
        Ok(true) => Ok(()),
        Ok(false) => Err(ReattachSkip::TmuxSessionGone),
        Err(error) => {
            log::warn!(
                target: "tddy_daemon::claude_cli_session",
                "could not tell whether the tmux session of {session_id} is alive: {}",
                error.message()
            );
            Err(ReattachSkip::TmuxProbeFailed)
        }
    }
}

/// The CLI agent the record names, resolved against the installed coding agents.
fn recorded_cli_agent(
    agents: Option<&crate::spec_launch::HostCodingAgents>,
    recorded_session_type: Option<&str>,
    session_id: &str,
) -> Result<crate::harness_from_spec::CliSessionType, ReattachSkip> {
    match crate::harness_from_spec::recorded_cli_session_type(agents, recorded_session_type) {
        Ok(Some(kind)) => Ok(kind),
        Ok(None) => {
            log::warn!(
                target: "tddy_daemon::claude_cli_session",
                "the record of {session_id} names no CLI agent's session type: its main terminal is not re-attached"
            );
            Err(ReattachSkip::NoSessionType)
        }
        Err(error) => {
            log::warn!(
                target: "tddy_daemon::claude_cli_session",
                "could not re-attach the main terminal of {session_id}: {}",
                error.message()
            );
            Err(ReattachSkip::AgentUnresolved)
        }
    }
}
