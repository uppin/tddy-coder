use std::sync::Arc;
use tddy_core::SessionMetadata;
use tddy_rpc::Status;

/// Whether a resume's recorded tmux session still holds a running agent, and why not when it
/// does not (`#live-truth` 2/5). The re-attach-only refusal and the phase reporting both decide
/// from this one probe, so a resume reports and refuses from the same fact.
pub(super) enum TmuxAgentState {
    /// The session runs no tmux agent: its resume relaunches without a re-attach step.
    NoTmuxAgent,
    /// The tmux session holds a running agent: the resume re-attaches to it.
    Running,
    /// The tmux session itself is gone, with where it was asked.
    Gone(String),
    /// The tmux session keeps a pane whose agent has exited, with where it was asked.
    Exited(String),
    /// The tmux could not be asked, with why.
    Unreachable(String),
}

impl TmuxAgentState {
    /// Whether this session runs a tmux agent at all, so its resume reports a re-attach step.
    pub(super) fn is_a_tmux_run(&self) -> bool {
        !matches!(self, Self::NoTmuxAgent)
    }
}

/// [`TmuxAgentState`] of the tmux session `metadata` records, probed where it runs: this host's
/// tmux for a host session, the session's target's tmux through its recorded target for a target
/// one. The probe runs through `target_shell` as given — a recorded one reports the probe the
/// way it reports every other command the resume runs on its target.
pub(super) async fn the_recorded_tmux_agent_state(
    os_user: &str,
    session_id: &str,
    metadata: &SessionMetadata,
    target_shell: &Option<Arc<dyn tddy_remote_shell::RemoteShell>>,
) -> TmuxAgentState {
    use tddy_cli_sessions::tmux::PaneState;
    if metadata.tmux_session.is_none() {
        return TmuxAgentState::NoTmuxAgent;
    }
    match (metadata.target.as_ref(), target_shell) {
        // A host tmux session's agent pane is probed on this host.
        (None, _) => {
            match crate::cli_harness_tmux::recorded_host_tmux_agent_state(os_user, session_id).await
            {
                Ok(PaneState::Running) => TmuxAgentState::Running,
                Ok(PaneState::Exited) => TmuxAgentState::Exited(format!(
                    "the agent of the tmux session of session {session_id} has exited"
                )),
                Ok(PaneState::SessionGone) => TmuxAgentState::Gone(format!(
                    "the tmux session is gone (tmux session of session {session_id})"
                )),
                Err(error) => TmuxAgentState::Unreachable(error.message().to_string()),
            }
        }
        // A target session's tmux is probed on its target.
        (Some(_), Some(shell)) => {
            let name = crate::remote_agent_launch::target_tmux_session_name(session_id);
            match crate::remote_agent_launch::target_tmux_session_lives(shell.as_ref(), &name).await
            {
                Ok(true) => TmuxAgentState::Running,
                Ok(false) => TmuxAgentState::Gone(format!(
                    "the tmux session is gone (tmux session {name} on the session's target)"
                )),
                Err(error) => TmuxAgentState::Unreachable(error.to_string()),
            }
        }
        // A target session whose target could not be resolved: the resume refuses further down,
        // and the probe has nothing to ask.
        (Some(_), None) => TmuxAgentState::Unreachable(
            "the session's target could not be resolved to ask its tmux".to_string(),
        ),
    }
}

/// Why a re-attach-only resume of `session_id` refuses: it re-attaches a living tmux session and
/// launches no agent, so anything else is named and refused.
pub(super) fn the_reattach_only_refusal(state: &TmuxAgentState, session_id: &str) -> Status {
    let why = match state {
        TmuxAgentState::Running => return Status::internal("a running tmux agent does not refuse"),
        TmuxAgentState::NoTmuxAgent => "the session records no tmux session".to_string(),
        TmuxAgentState::Gone(why)
        | TmuxAgentState::Exited(why)
        | TmuxAgentState::Unreachable(why) => why.clone(),
    };
    Status::failed_precondition(format!(
        "a re-attach-only resume of session {session_id} re-attaches a living tmux session and launches no agent: {why}"
    ))
}
