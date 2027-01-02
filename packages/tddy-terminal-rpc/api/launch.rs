//! What a started terminal runs, one start as the roster receives it, and one running terminal as a
//! listing reports it.

/// What a started terminal runs, as `StartTerminalSessionRequest.kind` names it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TerminalKind {
    /// The session user's login shell — an empty kind or `"bash"`.
    Bash,
    /// A CLI harness, by its session type (`"warp-cli"`, …). Whether the host runs it is the
    /// roster's to decide: only the host knows its harness registry.
    Agent(String),
    /// A tmux client attached to `session` on the host's tmux server for the session's OS user —
    /// kind `"tmux"` with a non-empty `tmux_session`. Stopping the terminal detaches it.
    Tmux { session: String },
    /// A tmux client on a **new** tmux session `session` started in the session's worktree (or
    /// attached, if one of that name appeared meanwhile) — kind `"tmux-new"`.
    TmuxNew { session: String },
    /// A CLI harness, by its session type, run in a tmux session of its own
    /// (`tddy-<session_id>-<terminal_id>`) as the session's OS user, the tab being a client of it —
    /// an agent kind with `wrappers: [tmux]`. A client that ends while its tmux session lives
    /// leaves the agent running.
    TmuxWrappedAgent { agent: String },
    /// The session user's login shell in a jail of its own over the session's worktree and sandbox
    /// grants — an empty kind or `"bash"` with `wrappers: [sandbox]`. Only a sandboxed session runs
    /// one; the jail ends with the tab (`#session-liveness` 5/8).
    SandboxedShell,
    /// A CLI harness, by its session type, in a jail of its own over the session's worktree and the
    /// agent's sandbox grants, in a conversation of its own — an agent kind with `wrappers:
    /// [sandbox]`. Only a sandboxed session runs one; the jail ends with the tab, and the tab keeps
    /// its session live while its agent runs (`#session-liveness` 7/8).
    SandboxedAgent { agent: String },
    /// The target user's login shell on the session's **target** — the machine its `.session.yaml`
    /// `target` names — in the session's worktree there, run through the session's remote shell as
    /// a local tab terminal: an empty kind or `"bash"` with `wrappers: [target]`. Only a target
    /// session runs one; it writes nothing of the session's main on the target
    /// (`#session-liveness` 6/8).
    TargetShell,
    /// A CLI harness, by its session type, on the session's **target** — found by its bare command on
    /// the target login's own `PATH`, in the session's worktree there, in a conversation of its own
    /// settled on the target — run through the session's remote shell as a local tab terminal: an
    /// agent kind with `wrappers: [target]`. Only a target session runs one; the daemon's host needs
    /// no copy of the agent, and nothing of the session's main is written on the target
    /// (`#session-liveness` 8/8).
    TargetAgent { agent: String },
    /// A tmux client attached to `session` on the session's **target**, through the target login's
    /// own tmux, in the session's worktree there — kind `"tmux"` with `wrappers: [target]`
    /// (`#target-tmux` 2/2).
    TargetTmux { session: String },
    /// A tmux client on a new tmux session `session` on the session's **target**, started in the
    /// session's worktree there (or attached, if one of that name is there) — kind `"tmux-new"` with
    /// `wrappers: [target]` (`#target-tmux` 2/2).
    TargetTmuxNew { session: String },
    /// A CLI harness, by its session type, run in a tmux session of its own on the session's
    /// **target**, the tab being a client of it — an agent kind with `wrappers: [target, tmux]`
    /// (`#target-tmux` 2/2). Closing the tab kills that tmux session there.
    TargetTmuxAgent { agent: String },
}

/// One running terminal as `ListTerminalSessions` reports it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TerminalDescriptor {
    pub terminal_id: String,
    /// The reserved main tool's session type, `"bash"` for a started shell, or the session type of
    /// the CLI harness a started agent terminal runs.
    pub kind: String,
    pub pid: u32,
    /// The tmux session a [`TerminalKind::Tmux`] terminal is attached to; `None` for every other
    /// kind.
    pub tmux_session: Option<String>,
}

/// One terminal start as the roster receives it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TerminalLaunch {
    pub kind: TerminalKind,
    /// The session user's login shell, as the serving subsystem resolved it; what a
    /// [`TerminalKind::Bash`] terminal runs.
    pub login_shell: String,
    /// The OS user the request's token maps to — who a [`TerminalKind::Tmux`] terminal runs as, so
    /// it reaches that user's own tmux server.
    pub os_user: String,
    /// The GitHub user the request's session token resolves to — whose vault a tab that must act for
    /// the session's owner (a jailed shell's provider route, `#session-liveness` 5/8) reads.
    pub subject: String,
}
