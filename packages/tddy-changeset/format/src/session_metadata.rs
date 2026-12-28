//! The `.session.yaml` record and its pure surface: the [`SessionMetadata`] every reader of a
//! session directory parses, the roles and accessors it answers, and the options a session
//! start records. The record's reads and writes through the filesystem port live in the store's
//! `:api` (`tddy_changeset_api::api::session_metadata`); `tddy-changeset` re-exports both at
//! this module's old path.
//!
//! Stored as `.session.yaml` in each session directory for daemon session discovery.

use serde::{Deserialize, Serialize};

/// Session metadata written to .session.yaml for daemon session listing.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SessionMetadata {
    pub session_id: String,
    pub project_id: String,
    pub created_at: String,
    pub updated_at: String,
    pub status: String,
    #[serde(default)]
    pub repo_path: Option<String>,
    #[serde(default)]
    pub pid: Option<u32>,
    #[serde(default)]
    pub tool: Option<String>,
    #[serde(default)]
    pub livekit_room: Option<String>,
    /// When true, the workflow is waiting on the user (plan/doc approval, clarifications, etc.).
    #[serde(default)]
    pub pending_elicitation: bool,
    /// Optional parent session when this session was created as a chain child (PRD: session chaining).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub previous_session_id: Option<String>,
    /// The session type the session was started as: one a tool file declares
    /// (`extensions.session.session_type` — `tool`, `claude-cli`, …) or the no-agent
    /// `workspace`. Absent in legacy files (a legacy `tddy-coder` record names its `tool` instead).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_type: Option<String>,
    /// Model id for claude-cli sessions (e.g. "opus", "claude-opus-5"). Absent in legacy files.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    /// Cursor chat id (`cursor-agent create-chat`) this cursor-cli session talks to. Every spawn
    /// for the session passes `--resume <id>`, so a resume continues the same chat instead of
    /// opening a new one. Absent for non-cursor sessions and legacy files.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cursor_chat_id: Option<String>,
    /// The handle a CLI harness printed for continuing its conversation when it last exited
    /// (Warp's `warp --resume <TOKEN>`), read back off the terminal. A resume passes it to the
    /// harness; absent until a run has printed one, and for harnesses that print none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub harness_resume_token: Option<String>,
    /// Granular activity status reported by per-worktree claude-cli hooks (e.g. "Running",
    /// "WaitingForInput"). Absent for tool sessions and legacy files. Set by `ReportSessionStatus`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub activity_status: Option<String>,
    /// Per-session token authorising claude-cli hooks to call `ReportSessionStatus`. Generated at
    /// session-start, persisted here, and baked into the worktree hook command. Absent for tool
    /// sessions and legacy files.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hook_token: Option<String>,
    /// When true, the claude-cli session runs inside a platform sandbox (darwin Seatbelt).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sandbox: Option<bool>,
    /// Coding agent the session was started with (e.g. "cursor", "claude"). Persisted so a resume
    /// restores the same agent instead of falling back to the default. Absent in legacy files.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent: Option<String>,
    /// Workflow recipe the session was started with (e.g. "pr-stack"). Persisted so a resume
    /// restores the same recipe. Absent in legacy files.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recipe: Option<String>,
    /// The session's agent roster (docs/ft/daemon/session-agent-roster.md). Restored verbatim on
    /// resume — a roster is operator intent, not something to re-derive from def sources that may
    /// have changed underneath it. Empty for a session with no agents.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub agents: Vec<crate::session_agent::SessionAgentRecord>,
    /// The roster revision the persisted `agents` represent, so a restarted daemon continues
    /// numbering from where it left off instead of restarting at zero — a consumer that saw rev 5
    /// would otherwise treat a fresh rev 1 as stale and keep serving a roster nobody has.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub agents_rev: u64,
    /// Tombstone for the superseded `specialized_agents` key. **Load-bearing**: this struct is
    /// `deny_unknown_fields`, so removing the key outright would make every pre-roster
    /// `.session.yaml` fail to parse — which the daemon and tddy-web read as "not a session",
    /// dropping a session whose agent process is still alive. Read, discarded, and never written
    /// back: its bare names name no daemon, so there is nothing to restore them into.
    #[serde(default, rename = "specialized_agents", skip_serializing)]
    pub legacy_specialized_agents: Vec<String>,
    /// Daemon instance holding this session's worktree, when the agent runs on another daemon
    /// (docs/ft/daemon/remote-managed-worktree.md). Absent for co-located sessions and legacy
    /// files. Persisted, unlike `SessionEntry.daemon_instance_id`, which is stamped at read time —
    /// a split session cannot be attributed by "who answered ListSessions", because two daemons
    /// each legitimately hold one half.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub codebase_daemon_instance_id: Option<String>,
    /// The paired `workspace` session on that daemon whose worktree this session works in. Absent
    /// for co-located sessions and legacy files.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub codebase_session_id: Option<String>,
    /// Daemon instance running the agent that works in *this* session's worktree, when this session
    /// is the `workspace` half of a split placement. The mirror image of
    /// `codebase_daemon_instance_id`, which the agent half carries. Absent for every other session,
    /// agent clones included, and for legacy files.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent_daemon_instance_id: Option<String>,
    /// The paired session on that daemon whose agent works in this worktree. Absent for every other
    /// session, agent clones included, and for legacy files.
    ///
    /// Load-bearing rather than informational: a tool the roster withdraws from a split session's
    /// main agent is refused inside the jail the *agent* half runs, and the attach that withdraws it
    /// is routed here, to the half that keeps the roster. Without this field a `workspace` session
    /// that no agent works in — a standalone checkout, an agent clone — is indistinguishable from
    /// one that is, and a tool-replacing agent is accepted onto it while nothing enforces the
    /// withdrawal.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent_session_id: Option<String>,
    /// OpenSSH `Host` alias the code-managing daemon uses as the exec target. Absent = LocalShell
    /// (this host's filesystem). When set, `repo_path` is the worktree on that SSH target, and
    /// every exec-catalog tool runs there via RemoteShell. See
    /// docs/ft/web/1-WIP/PRD-2026-09-14-ssh-exec.md.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ssh_config_host: Option<String>,
    /// Where the session's agent runs when that is not this daemon's host
    /// (`StartSessionRequest.target`): the daemon reaches it through a remote shell, `repo_path` is
    /// the worktree there, and the agent uses its own file and shell tools there. Unlike
    /// `ssh_config_host`, which keeps the agent on this host. Absent for every session whose agent
    /// runs here, and for legacy files; never written when absent, so such a record reads exactly
    /// as before. An older daemon cannot read a record carrying it: this struct refuses unknown
    /// fields.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<crate::session_target::SessionTarget>,
    /// Who started the session on its `target` — the GitHub login whose vault reaches it — so a
    /// watcher, a startup pass and a lazy re-attach, none of which has a caller, can resolve the
    /// target again (`#target-reconnect` 2/3, D3). A GitHub login, not a secret. Absent for host
    /// sessions, and for target sessions recorded before it was kept: those are left for Resume,
    /// never resolved by guessing a subject from the OS user.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner_subject: Option<String>,
    /// The session was started in managed-codebase mode: its agent reaches the code only through
    /// daemon tools. Absent reads as `false`, and `false` is never written, so a file from before
    /// this field reads exactly as it did. See `#project-home` 3/7.
    #[serde(default, skip_serializing_if = "is_false")]
    pub managed_codebase: bool,
    /// The session's standing role; absent for an ordinary session. [`PROJECT_HOME_ROLE`] marks
    /// the project's read-only home session. See `#project-home` 4/7.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_role: Option<String>,
    /// The reasoning effort level the session was started at (`StartSessionRequest.effort`), for a
    /// resume to launch the agent at again. Absent for a session started without one, and for
    /// legacy files; never written empty.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effort: Option<String>,
    /// The tmux session the agent runs in, when the session was started with `run_in_tmux`
    /// (docs/ft/daemon/claude-cli-session.md § tmux mode). Absent for every session whose
    /// agent is the PTY child itself, and for legacy files. For a tmux-run session `pid` is the
    /// pane's process, not the tmux client's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tmux_session: Option<String>,
    /// The mark an orchestrator put on this session — paused, blocked or done, with its note — set
    /// by `SetSessionMark` (`#orchestrators` 5/11). Absent for an unmarked session and for legacy
    /// files; never written when absent, so an unmarked record reads exactly as before. An older
    /// daemon cannot read a marked record: this struct refuses unknown fields.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub orchestration_mark: Option<crate::orchestration_mark::OrchestrationMark>,
    /// Every conversation the session's agent has had, oldest first; the last is the one a resume
    /// continues (`#orchestrators` 6/11). The first is written at start and each conversation
    /// rotation the agent's spec declares (`/clear` in Claude Code) is appended — none is ever
    /// dropped. Empty for a session recorded before the list existed, which resumes by its own
    /// id; never written when empty. An older daemon cannot read a record carrying it: this struct
    /// refuses unknown fields.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub agent_conversations: Vec<crate::agent_conversation::AgentConversation>,
    /// The name an operator or an orchestrator gave the session — `RenameSession`, or the start's
    /// `display_name` — already normalised by [`normalize_display_name` (the display-name codec, `tddy-changeset`)]
    /// (trimmed, never empty, at most its length ceiling
    /// characters). It names the session ahead of the derived label
    /// ([`crate::session_label::session_display_label`]). Absent for a session never named, or whose
    /// name was cleared, and for legacy files; never written when absent, so an unnamed record reads
    /// exactly as before. An older daemon cannot read a named record: this struct refuses unknown
    /// fields.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub display_name: Option<String>,
}

/// [`SessionMetadata::session_role`] of a project's project-home session.
pub const PROJECT_HOME_ROLE: &str = "project-home";

/// [`SessionMetadata::session_role`] of an **orchestrator** session: a read-only session on the
/// project's home worktree with main's reach, of which a project may run any number beside its
/// main. Requested on `StartSession` (`#orchestrators` 1/11); unlike [`PROJECT_HOME_ROLE`] it is
/// never auto-stopped and never recorded as the project's main.
pub const ORCHESTRATOR_ROLE: &str = "orchestrator";

/// Whether `role` grants main's reach: true for [`PROJECT_HOME_ROLE`] and [`ORCHESTRATOR_ROLE`],
/// false for an empty or any other role. The one decision point every "is this an orchestrator?"
/// gate asks — the read-only guard, the offered tool set, the launch wiring, the owner check — so
/// none of them compares the role string itself. Auto-stop alone keeps matching main's role.
#[must_use]
pub fn is_orchestrator_role(role: &str) -> bool {
    role == PROJECT_HOME_ROLE || role == ORCHESTRATOR_ROLE
}

fn is_false(value: &bool) -> bool {
    !*value
}

/// Keeps `agents_rev: 0` out of the file, so a session with no roster writes no roster keys at all
/// and its `.session.yaml` reads exactly as it did before rosters existed. Takes a reference
/// because that is the shape serde's `skip_serializing_if` calls.
fn is_zero(rev: &u64) -> bool {
    *rev == 0
}

/// The agent daemon and the session on it whose agent works in *this* session's worktree, or `None`
/// when no agent elsewhere does.
///
/// The mirror of `tddy_daemon::split_session::split_pairing`, read on the `workspace` half, and
/// subject to the same rule for the same reason: half a pairing names a host but nothing on it that
/// works in the checkout, so it is read as none rather than acted on.
///
/// Only a split placement records it. A standalone workspace session and an agent clone's checkout
/// both leave it absent — which is what lets the daemon tell "the codebase half of a split session"
/// apart from "a `workspace` session" at all, a distinction tool withdrawal depends on
/// (`tddy_daemon::connection_service` § refuse_unenforceable_withdrawal).
///
/// Lives beside [`SessionMetadata`] rather than in the daemon's `split_session` module because two
/// unrelated readers need it — the split-placement logic and the session-file readers — and a
/// session-file reader reaching into `split_session` for it made the two mutually dependent.
#[must_use]
pub fn paired_agent(meta: &SessionMetadata) -> Option<(&str, &str)> {
    fn non_blank(field: &Option<String>) -> Option<&str> {
        field.as_deref().map(str::trim).filter(|s| !s.is_empty())
    }
    Some((
        non_blank(&meta.agent_daemon_instance_id)?,
        non_blank(&meta.agent_session_id)?,
    ))
}

/// Whether the session's agent reads this host's filesystem directly, so a path on this host —
/// one dropped from the operator's file manager onto the session's terminal — names a file the
/// agent can open.
///
/// Every placement that confines or relocates the agent answers `false`: a jailed agent
/// (`sandbox`, whose Seatbelt profile reads strictly) or one that reaches the code only through
/// daemon tools (`managed_codebase`); an agent paired with a checkout elsewhere, which is every
/// split placement including the sandboxed-codebase one (`codebase_daemon_instance_id`); one whose
/// tools run on an SSH target (`ssh_config_host`); one that itself runs on a target (`target`),
/// which opens that machine's files, not this host's; and a `workspace` session, which is a
/// checkout with no agent of its own. Those sessions still receive dropped files — uploaded into the session
/// directory, which each of them can see — but never a raw host path.
#[must_use]
pub fn reads_host_paths(meta: &SessionMetadata) -> bool {
    fn names_something(field: &Option<String>) -> bool {
        field.as_deref().is_some_and(|s| !s.trim().is_empty())
    }
    meta.sandbox != Some(true)
        && !meta.managed_codebase
        && !names_something(&meta.codebase_daemon_instance_id)
        && !names_something(&meta.ssh_config_host)
        && meta.target.is_none()
        && !meta
            .session_type
            .as_deref()
            .is_some_and(tddy_workflow::is_no_agent_session_type)
}

pub const SESSION_METADATA_FILENAME: &str = ".session.yaml";

/// Options for [`write_initial_tool_session_metadata`] (CLI, gRPC daemon, LiveKit, TUI).
#[derive(Debug, Clone, Default)]
pub struct InitialToolSessionMetadataOpts {
    pub project_id: String,
    pub repo_path: Option<String>,
    pub pid: Option<u32>,
    pub tool: Option<String>,
    pub livekit_room: Option<String>,
    /// When set, `.session.yaml` records the stacked-from parent session id.
    pub previous_session_id: Option<String>,
    /// The session type to record; `None` records none.
    pub session_type: Option<String>,
    /// Model id for claude-cli sessions.
    pub model: Option<String>,
    /// Initial granular activity status for claude-cli sessions. Usually `None` for tool sessions.
    pub activity_status: Option<String>,
    /// Per-session hook token for claude-cli sessions. `None` for tool sessions.
    pub hook_token: Option<String>,
    /// When true, the claude-cli session runs inside a platform sandbox (darwin Seatbelt).
    pub sandbox: Option<bool>,
    /// Coding agent the session was started with (e.g. "cursor", "claude").
    pub agent: Option<String>,
    /// Workflow recipe the session was started with (e.g. "pr-stack").
    pub recipe: Option<String>,
}

impl SessionMetadata {
    /// The `.session.yaml` record a newly created session directory starts with: the id and
    /// project the spawner names, `status: "active"`, and every other field at its default.
    ///
    /// The record the store `:api`'s `write_initial_tool_session_metadata_on` writes and the
    /// test fixtures lay out; one constructor, so both shape a session start the same way.
    #[must_use]
    pub fn initial_tool(session_id: String, opts: InitialToolSessionMetadataOpts) -> Self {
        let now = chrono::Utc::now().to_rfc3339();
        Self {
            effort: None,
            session_id,
            project_id: opts.project_id,
            created_at: now.clone(),
            updated_at: now,
            status: "active".to_string(),
            repo_path: opts.repo_path,
            pid: opts.pid,
            tool: opts.tool,
            livekit_room: opts.livekit_room,
            pending_elicitation: false,
            previous_session_id: opts.previous_session_id,
            session_type: opts.session_type,
            model: opts.model,
            cursor_chat_id: None,
            harness_resume_token: None,
            activity_status: opts.activity_status,
            hook_token: opts.hook_token,
            sandbox: opts.sandbox,
            agent: opts.agent,
            recipe: opts.recipe,
            agents: Vec::new(),
            agents_rev: 0,
            legacy_specialized_agents: Vec::new(),
            // Split placement is claude-cli only, and those sessions write their metadata directly —
            // a session created here always works in a worktree on this host, and no agent elsewhere
            // works in it.
            codebase_daemon_instance_id: None,
            codebase_session_id: None,
            agent_daemon_instance_id: None,
            agent_session_id: None,
            ssh_config_host: None,
            target: None,
            owner_subject: None,
            managed_codebase: false,
            session_role: None,
            tmux_session: None,
            orchestration_mark: None,
            agent_conversations: Vec::new(),
            display_name: None,
        }
    }
}
