use crate::cli_agent_steps::ResumedWiring;
use crate::usage_context::{record_usage_context, UsageSubject};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tddy_core::write_session_metadata_on;
use tddy_core::SessionMetadata;
use tddy_daemon_kernel::user_paths::home_dir_for_user;
use tddy_rpc::Response;
use tddy_rpc::Status;
use tddy_service_interface::proto::session::ResumeSessionResponse;
use tddy_session_files_api::api::attachment_progress::AttachmentProgressSink;

pub(super) fn resumed_worktree(
    session_dir: &Path,
    metadata: &SessionMetadata,
    split: &Option<tddy_session_split::split_session::SplitAgentWiring>,
) -> PathBuf {
    split
        .as_ref()
        .map(|split| split.context_dir.clone())
        .or_else(|| metadata.repo_path.as_ref().map(PathBuf::from))
        .unwrap_or_else(|| session_dir.to_path_buf())
}

/// The stopped session a resume relaunches.
pub(super) struct ResumedSession<'a> {
    pub(in crate::opencode_cli_spawn) session_id: &'a str,
    pub(in crate::opencode_cli_spawn) session_dir: &'a Path,
    pub(in crate::opencode_cli_spawn) meta: SessionMetadata,
    /// Where the agent resumes: its worktree, or a split agent's context directory.
    pub(in crate::opencode_cli_spawn) worktree: PathBuf,
    /// The project's account identity pairs the resumed agent's commits carry (empty keeps the
    /// checkout's own, and a split agent's).
    pub(in crate::opencode_cli_spawn) git_environment: Vec<(String, String)>,
    /// A split session's re-derived wiring: its pre-rendered flags (the roster's withdrawals, the
    /// `tddy-tools` registration) and its `TDDY_REMOTE_*` transport, as its split spawn gives them.
    pub(in crate::opencode_cli_spawn) split:
        Option<tddy_session_split::split_session::SplitAgentWiring>,
    /// The OS user the session runs as, for the child's `HOME`/`PATH` overrides.
    pub(in crate::opencode_cli_spawn) os_user: &'a str,
    /// What the resumed agent is given again: a role's restriction, the managed workflow, notify.
    pub(in crate::opencode_cli_spawn) wiring: ResumedWiring,
    /// Where the main terminal's recording is kept.
    pub(in crate::opencode_cli_spawn) tddy_data_dir: &'a Path,
    /// The launch scripts cached in the tddy home, which a resume on a target reads; `None`, on
    /// a host given none, refuses such a resume.
    pub(in crate::opencode_cli_spawn) launch_scripts:
        Option<Arc<dyn tddy_host_roster_api::api::launch_scripts::CachedLaunchScripts>>,
    /// The filesystem the resume reads and writes through.
    pub(in crate::opencode_cli_spawn) fs: std::sync::Arc<dyn tddy_fs_contract::Fs>,
    /// How long a target session's resumed agent must stay up to count as started.
    pub(in crate::opencode_cli_spawn) startup_window: std::time::Duration,
    /// How long a target session's resumed agent may take to be started there.
    pub(in crate::opencode_cli_spawn) start_timeout: std::time::Duration,
    /// Where a target session's followed hooks are delivered, and the registry its follower is
    /// kept in.
    pub(in crate::opencode_cli_spawn) hook_delivery:
        Option<Arc<dyn crate::remote_hook_delivery::HookReportDelivery>>,
    pub(in crate::opencode_cli_spawn) hook_followers:
        crate::remote_hook_follower::RemoteHookFollowers,
    /// The shell that reaches the session's target, resolved from its recorded target.
    pub(in crate::opencode_cli_spawn) target_shell: Option<Arc<dyn tddy_remote_shell::RemoteShell>>,
    /// Where the resumed agent's tmux session lives on its target (`#target-reconnect` 2/3).
    pub(in crate::opencode_cli_spawn) tmux_location:
        Option<tddy_cli_sessions::tmux_location::SharedTmuxLocation>,
    /// Where the resume's progress goes: a streaming client's, or nowhere on the unary path.
    pub(in crate::opencode_cli_spawn) progress: &'a AttachmentProgressSink,
    /// Whether the agent's tmux session lives, so the launch re-attaches instead of relaunching:
    /// a re-attach reports no file-placing or agent steps, because it runs none of them.
    pub(in crate::opencode_cli_spawn) tmux_relives: bool,
    /// A re-attach-only resume's launch refuses a gone tmux session instead of relaunching, so
    /// the mode's promise holds even when the tmux dies between this resume's two probes.
    pub(in crate::opencode_cli_spawn) reattach_only: bool,
    /// `ResumeSessionRequest.legacy_connect`: relaunch through the previous many-call path
    /// explicitly. Refused without a recorded target, before anything is re-wired.
    pub(in crate::opencode_cli_spawn) legacy_connect: bool,
}

/// A session whose worktree is gone has nothing for its agent to continue.
pub(super) fn refuse_a_resume_without_its_worktree(
    session_type: &str,
    worktree_path: &Path,
) -> Result<(), Status> {
    if worktree_path.exists() {
        return Ok(());
    }
    Err(Status::failed_precondition(format!(
        "worktree no longer exists; cannot resume {session_type} session"
    )))
}

pub(super) fn hooks_append_to_the_target_log(
    meta: &SessionMetadata,
    worktree_path: &Path,
    wiring: &mut ResumedWiring,
) {
    // Every resume renders its hooks again from the recorded token, argv and file alike. On a
    // target they append to the hook log there, which this launch recreates and follows again.
    if meta.target.is_some() {
        if let Some(hooks) = &mut wiring.hooks {
            hooks.point_at_the_target_log(worktree_path);
        }
    }
}

pub(super) fn record_the_resumed_usage_context(
    fs: &dyn tddy_fs_contract::Fs,
    session_dir: &Path,
    meta: &SessionMetadata,
    worktree_path: &Path,
    os_user: &str,
    spec: &tddy_coding_agent_specs::CodingAgentSpec,
    conversation: &crate::cli_agent_steps::conversation::LaunchConversation,
) -> Result<(), Status> {
    record_usage_context(
        fs,
        session_dir,
        &spec.id,
        home_dir_for_user(os_user),
        &UsageSubject::new(
            conversation.usage_id(),
            meta.model.as_deref().unwrap_or_default(),
        ),
        worktree_path,
    )?;
    Ok(())
}

pub(super) fn record_the_resumed_session(
    fs: &dyn tddy_fs_contract::Fs,
    session_dir: &Path,
    meta: SessionMetadata,
    conversation: crate::cli_agent_steps::conversation::LaunchConversation,
    launched: super::super::harness_launch::LaunchedHarness,
) -> Result<(), Status> {
    let mut updated = meta;
    updated.cursor_chat_id = conversation
        .recorded_chat_id()
        .map(str::to_string)
        .or(updated.cursor_chat_id);
    updated.pid = Some(launched.pid);
    updated.tmux_session = launched.tmux_session;
    updated.status = "active".to_string();
    updated.updated_at = chrono::Utc::now().to_rfc3339();
    write_session_metadata_on(fs, session_dir, &updated)
        .map_err(|e| Status::internal(format!("failed to update session metadata: {e}")))?;
    Ok(())
}

pub(super) fn resumed_session_response(
    session_id: &str,
) -> Result<Response<ResumeSessionResponse>, Status> {
    Ok(Response::new(ResumeSessionResponse {
        session_id: session_id.to_string(),
        livekit_room: String::new(),
        livekit_url: String::new(),
        livekit_server_identity: String::new(),
        restored_tabs: Vec::new(),
    }))
}

/// What a split session adds to a resume's launch.
pub(super) struct SplitLaunchParts {
    pub(super) args: Vec<String>,
    pub(super) env: Vec<(String, String)>,
    pub(super) pointer: Option<tddy_core::session_pointer::SessionPointer>,
}

/// A split session's extra flags, its env and its pointer: the pointer is the one its wiring was
/// re-derived with; any other session's is the one its own wiring carries. Which one is decided by
/// the session's kind, never by absence: a split session whose wiring carries no pointer is refused.
pub(super) fn split_launch_parts(
    split: Option<tddy_session_split::split_session::SplitAgentWiring>,
    wiring: &ResumedWiring,
) -> Result<SplitLaunchParts, Status> {
    match split {
        Some(split) => Ok(SplitLaunchParts {
            args: split.extra_args,
            env: split.env,
            pointer: Some(split.session_pointer.ok_or_else(|| {
                Status::internal("a split session's wiring carries no session pointer")
            })?),
        }),
        None => Ok(SplitLaunchParts {
            args: Vec::new(),
            env: Vec::new(),
            pointer: wiring.session_pointer.clone(),
        }),
    }
}
