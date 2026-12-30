use crate::cli_session_manager::tmux_reattach::TmuxRun;
use crate::tmux_location::TmuxUnreachable;
use crate::tmux_location::{HostTmux, SharedTmuxLocation};
use std::sync::Arc;

impl TmuxRun {
    pub fn with_location(
        session: Option<&str>,
        os_user: Option<&str>,
        location: Option<SharedTmuxLocation>,
    ) -> Self {
        let location = location.or_else(|| match (session, os_user) {
            (Some(_), Some(user)) => Some(Arc::new(HostTmux::new(user)) as SharedTmuxLocation),
            _ => None,
        });
        TmuxRun {
            session: session.map(str::to_string),
            os_user: os_user.map(str::to_string),
            location,
        }
    }

    /// The tmux session the terminal is a client of, when it is one.
    pub(crate) fn session(&self) -> Option<&str> {
        self.session.as_deref()
    }

    /// The same run, but not a client of an agent's tmux session (a `tmux` tab on a person's own
    /// session): nothing to classify or watch when its client ends.
    pub(crate) fn not_a_client(self) -> Self {
        TmuxRun {
            session: None,
            location: None,
            ..self
        }
    }

    /// The OS user the terminal ran as; `None` when it ran as the daemon's own user.
    pub(crate) fn os_user(&self) -> Option<&str> {
        self.os_user.as_deref()
    }

    /// Whether the terminal is a client of a tmux session (a tmux-run main), rather than the
    /// agent's own process (a PTY-run main).
    pub(crate) fn is_tmux_run(&self) -> bool {
        self.session.is_some()
    }
}

/// What a detach watcher knows of its agent when it takes a session over, before its own first
/// probe.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FirstHold {
    /// A probe has just found the agent's tmux session alive: the session is live.
    Live,
    /// Nothing has answered: the session is unreachable until the first probe does.
    Unreachable,
}

/// How a main terminal's process ended, and how a watcher taking it over would hold it. A probe
/// that cannot be asked keeps the session's state: nothing is torn down on a guess (D6).
pub(crate) async fn classify_ended_main(tmux_run: TmuxRun) -> (MainExit, FirstHold) {
    let TmuxRun {
        session, location, ..
    } = tmux_run;
    let Some(name) = session else {
        return (MainExit::AgentEnded, FirstHold::Unreachable);
    };
    let Some(location) = location else {
        return (MainExit::AgentEnded, FirstHold::Unreachable);
    };
    match location.session_lives(&name).await {
        Ok(true) => (MainExit::ClientOnly, FirstHold::Live),
        Ok(false) => (MainExit::AgentEnded, FirstHold::Unreachable),
        Err(error) => {
            log::warn!(
                target: "tddy_daemon::claude_cli_session",
                "could not tell whether a main terminal's agent is still running at {}, so its session is kept: {error}",
                location.describe()
            );
            (MainExit::ClientOnly, FirstHold::Unreachable)
        }
    }
}

/// Why a main terminal's process ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MainExit {
    /// The tmux *client* ended (a detach, a shutdown) and the agent's tmux session is alive: the
    /// terminal entry is dropped, but the session's workflow and exposure stay.
    ClientOnly,
    /// The agent ended — a PTY-run main, or a tmux-run main whose tmux session is gone: today's
    /// main-exit cleanup.
    AgentEnded,
}

/// Classify the end of a main terminal. `tmux_session` is the terminal's recorded tmux session
/// (`None` for a PTY-run main); the probe is injected so the decision is testable without a tmux
/// server. A probe that cannot be asked keeps the session (D6). A terminal without a tmux
/// session never probes.
pub fn classify_main_exit(
    tmux_session: Option<&str>,
    probe: impl FnOnce(&str) -> Result<bool, TmuxUnreachable>,
) -> MainExit {
    match tmux_session {
        Some(name) => match probe(name) {
            Ok(true) => MainExit::ClientOnly,
            Ok(false) => MainExit::AgentEnded,
            Err(_) => MainExit::ClientOnly,
        },
        None => MainExit::AgentEnded,
    }
}
