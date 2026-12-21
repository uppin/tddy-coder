//! The call that starts a session's agent on its target, as a recorded remote call
//! (`#start-tab` 2/8).
//!
//! [`launch_on_target`](super::launch_on_target) builds the agent's client through
//! [`RemoteShell::interactive_call`](tddy_remote_shell::RemoteShell::interactive_call), so a recorded
//! shell tells the start the call began before the agent is judged; once it is judged, the launch
//! settles the call here with what the judgement found.

use tddy_remote_shell::{InteractiveCall, RemoteCallOutcome};

/// How the agent's start was judged, as the launch call is settled with it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LaunchJudged {
    /// The agent outlived its startup window: the call is [`RemoteCallOutcome::Attached`].
    Started,
    /// The agent exited inside its window, with `status` when the terminal recorded one.
    ExitedDuringStartup { status: Option<i32> },
    /// The agent never wrote its pid, or never answered a liveness probe, within its bound: the
    /// target did not run it, as far as this host can tell.
    NeverStarted,
}

/// Settles `call` — when the shell recorded one — with the outcome `judged` names.
pub(crate) fn settle_launch_call(call: Option<InteractiveCall>, judged: LaunchJudged) {
    let Some(call) = call else {
        return;
    };
    let outcome = match judged {
        LaunchJudged::Started => RemoteCallOutcome::Attached,
        LaunchJudged::ExitedDuringStartup { status } => RemoteCallOutcome::Exited {
            code: status.unwrap_or(-1),
        },
        LaunchJudged::NeverStarted => RemoteCallOutcome::Unreachable,
    };
    call.settle(outcome);
}
