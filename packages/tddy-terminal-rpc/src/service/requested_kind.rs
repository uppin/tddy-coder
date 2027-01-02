//! How a `StartTerminalSessionRequest`'s kind, tmux session and wrappers are read into a
//! [`TerminalKind`]: what may wrap what.

use tddy_rpc::Status;
use tddy_terminal_rpc_interface::proto::terminal_session::LaunchNode;

use crate::api::{
    TerminalKind, SANDBOX_WRAPPER_KIND, TARGET_WRAPPER_KIND, TMUX_KIND, TMUX_NEW_KIND,
    TMUX_WRAPPER_KIND,
};

/// The kind a request names, with the tmux session it names for a [`TMUX_KIND`] terminal;
/// surrounding whitespace is ignored. A tmux kind without a session is `INVALID_ARGUMENT`.
pub fn requested_kind(kind: &str, tmux_session: &str) -> Result<TerminalKind, Status> {
    let kind = kind.trim();
    if kind == TMUX_KIND {
        let session = tmux_session.trim();
        if session.is_empty() {
            return Err(Status::invalid_argument(
                "a tmux terminal names the tmux session it attaches to",
            ));
        }
        return Ok(TerminalKind::Tmux {
            session: session.to_string(),
        });
    }
    if kind == TMUX_NEW_KIND {
        // Only the empty name is refused here. The name is trimmed and validated by the host's
        // `tmux_session_name`, so a whitespace-only name is refused with that message.
        if tmux_session.is_empty() {
            return Err(Status::invalid_argument(
                "a tmux terminal on a new session names the session it creates",
            ));
        }
        return Ok(TerminalKind::TmuxNew {
            session: tmux_session.to_string(),
        });
    }
    Ok(match kind {
        "" | "bash" => TerminalKind::Bash,
        agent => TerminalKind::Agent(agent.to_string()),
    })
}

/// The kind a request names wrapped in `wrappers` (outermost first): with no wrappers, what
/// [`requested_kind`] reads. A single [`TMUX_WRAPPER_KIND`] wrapper around an agent kind is
/// a [`TerminalKind::TmuxWrappedAgent`]; a single [`SANDBOX_WRAPPER_KIND`] wrapper around the
/// login shell is a [`TerminalKind::SandboxedShell`], and around an agent kind a
/// [`TerminalKind::SandboxedAgent`]; a single [`TARGET_WRAPPER_KIND`] wrapper around the login
/// shell is a [`TerminalKind::TargetShell`], and around an agent kind a
/// [`TerminalKind::TargetAgent`]. Any other wrapper kind, a tmux wrapper around something that is
/// not an agent, or a sandbox or target wrapper around something that is neither the login shell
/// nor an agent, is `INVALID_ARGUMENT` naming what was refused.
pub fn requested_wrapped_kind(
    kind: &str,
    tmux_session: &str,
    wrappers: &[LaunchNode],
) -> Result<TerminalKind, Status> {
    let Some((wrapper, inner)) = wrappers.split_first() else {
        return requested_kind(kind, tmux_session);
    };
    if wrapper.kind == SANDBOX_WRAPPER_KIND {
        // An agent in a jail of its own is `sandbox-agent-tab`'s (`#session-liveness` 7/8).
        if let Ok(TerminalKind::Agent(agent)) = requested_kind(kind, tmux_session) {
            return sandboxed_agent(agent, inner);
        }
        return sandboxed(kind, tmux_session, inner);
    }
    if wrapper.kind == TARGET_WRAPPER_KIND {
        // An agent on a target is `target-agent-tab`'s (`#session-liveness` 8/8); in tmux there,
        // `#target-tmux` 2/2's.
        if let Ok(TerminalKind::Agent(agent)) = requested_kind(kind, tmux_session) {
            if let Some((_, rest)) = inner
                .split_first()
                .filter(|(tmux, _)| tmux.kind == TMUX_WRAPPER_KIND)
            {
                return on_target_in_tmux(agent, rest);
            }
            return on_target_agent(agent, inner);
        }
        return on_target(kind, tmux_session, inner);
    }
    if wrapper.kind != TMUX_WRAPPER_KIND {
        return Err(Status::invalid_argument(format!(
            "a terminal cannot be wrapped in {:?}: only {TMUX_WRAPPER_KIND:?} wraps a terminal",
            wrapper.kind
        )));
    }
    if let Some(refused) = inner.first() {
        return Err(Status::invalid_argument(format!(
            "a terminal cannot be wrapped in {:?} inside {TMUX_WRAPPER_KIND:?}: only one \
             {TMUX_WRAPPER_KIND:?} wrapper is accepted",
            refused.kind
        )));
    }
    match requested_kind(kind, tmux_session)? {
        TerminalKind::Agent(agent) => Ok(TerminalKind::TmuxWrappedAgent { agent }),
        _ => Err(Status::invalid_argument(format!(
            "only an agent can be wrapped in {TMUX_WRAPPER_KIND:?}, not {:?}",
            kind.trim()
        ))),
    }
}

/// What `kind` wrapped in a [`SANDBOX_WRAPPER_KIND`] wrapper (with `inner` wrappers inside it)
/// runs: the login shell only.
fn sandboxed(kind: &str, tmux_session: &str, inner: &[LaunchNode]) -> Result<TerminalKind, Status> {
    if let Some(refused) = inner.first() {
        return Err(Status::invalid_argument(format!(
            "a terminal cannot be wrapped in {:?} inside {SANDBOX_WRAPPER_KIND:?}: a sandbox \
             wraps the login shell alone",
            refused.kind
        )));
    }
    match requested_kind(kind, tmux_session)? {
        TerminalKind::Bash => Ok(TerminalKind::SandboxedShell),
        _ => Err(Status::invalid_argument(format!(
            "only the login shell can be wrapped in {SANDBOX_WRAPPER_KIND:?} here, not {:?}",
            kind.trim()
        ))),
    }
}

/// What the agent kind `agent` wrapped in a [`SANDBOX_WRAPPER_KIND`] wrapper (with `inner`
/// wrappers inside it) runs: the agent in a jail of its own. A wrapper inside the sandbox is
/// `INVALID_ARGUMENT` naming it.
fn sandboxed_agent(agent: String, inner: &[LaunchNode]) -> Result<TerminalKind, Status> {
    if let Some(refused) = inner.first() {
        return Err(Status::invalid_argument(format!(
            "a terminal cannot be wrapped in {:?} inside {SANDBOX_WRAPPER_KIND:?}: a sandbox \
             wraps an agent alone",
            refused.kind
        )));
    }
    Ok(TerminalKind::SandboxedAgent { agent })
}

/// What `kind` wrapped in a [`TARGET_WRAPPER_KIND`] wrapper (with `inner` wrappers inside it)
/// runs: the login shell only; an agent on a target is [`on_target_agent`]'s.
fn on_target(kind: &str, tmux_session: &str, inner: &[LaunchNode]) -> Result<TerminalKind, Status> {
    if let Some(refused) = inner.first() {
        return Err(Status::invalid_argument(format!(
            "a terminal cannot be wrapped in {:?} inside {TARGET_WRAPPER_KIND:?}: a target \
             wraps the login shell or tmux alone",
            refused.kind
        )));
    }
    match requested_kind(kind, tmux_session)? {
        TerminalKind::Bash => Ok(TerminalKind::TargetShell),
        TerminalKind::Tmux { session } => Ok(TerminalKind::TargetTmux { session }),
        TerminalKind::TmuxNew { session } => Ok(TerminalKind::TargetTmuxNew { session }),
        _ => Err(Status::invalid_argument(format!(
            "only the login shell or tmux can be wrapped in {TARGET_WRAPPER_KIND:?} here, not {:?}",
            kind.trim()
        ))),
    }
}

/// What the agent kind `agent` wrapped in `[target, tmux]` (with `inner` wrappers inside the
/// tmux) runs: the agent in a tmux session of its own on the session's target
/// (`#target-tmux` 2/2). A wrapper inside the tmux is `INVALID_ARGUMENT` naming it.
fn on_target_in_tmux(agent: String, inner: &[LaunchNode]) -> Result<TerminalKind, Status> {
    if let Some(refused) = inner.first() {
        return Err(Status::invalid_argument(format!(
            "a terminal cannot be wrapped in {:?} inside {TARGET_WRAPPER_KIND:?} and \
             {TMUX_WRAPPER_KIND:?}: tmux on a target wraps an agent alone",
            refused.kind
        )));
    }
    Ok(TerminalKind::TargetTmuxAgent { agent })
}

/// What the agent kind `agent` wrapped in a [`TARGET_WRAPPER_KIND`] wrapper (with `inner`
/// wrappers inside it) runs: the agent on the session's target. A wrapper inside the target is
/// `INVALID_ARGUMENT` naming it.
fn on_target_agent(agent: String, inner: &[LaunchNode]) -> Result<TerminalKind, Status> {
    if let Some(refused) = inner.first() {
        return Err(Status::invalid_argument(format!(
            "a terminal cannot be wrapped in {:?} inside {TARGET_WRAPPER_KIND:?}: a target \
             wraps an agent alone",
            refused.kind
        )));
    }
    Ok(TerminalKind::TargetAgent { agent })
}
