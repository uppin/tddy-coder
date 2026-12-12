//! Resuming a CLI harness session: its re-derived wiring, its worktree and the agent restarted on
//! it.

use super::resume_guard::{claim_the_main_launch, log_resumed, log_resuming};
use crate::cli_agent_steps::conversation::resumed_or_adopted_conversation;
use crate::cli_agent_steps::conversation::ConversationStart;
use crate::cli_agent_steps::conversation::ConversationTarget;
use crate::cli_agent_steps::host_launch_slots::render_host_launch_slots;
use crate::cli_agent_steps::host_launch_slots::HostLaunchSlots;
use crate::cli_agent_steps::ResumedWiring;
use crate::cli_resume_token::{resume_token_recorder, settled_resume_token};
use crate::cli_route_launch::resume_cli_route;
use crate::cli_session_pointer::removing_session_pointer_on_exit;
use crate::cursor_from_spec::node_launcher_of;
use crate::effort_launch::effort_launch;
use crate::harness_from_spec::{
    harness_template_params, resume_token_adapter, CliSessionAgent, CliSessionType, HarnessLaunch,
};
use crate::opencode_cli_spawn::harness_launch::{
    launch, HarnessFollowers, HarnessRemote, HarnessRun, HarnessSession, HarnessSpecLaunch,
};
use crate::session_acting_identity::SessionAccountAccess;
use crate::start_keepalive::{
    with_activity_keepalive, STARTING_ACTIVITY, START_KEEPALIVE_INTERVAL,
};
use crate::usage_context::{record_usage_context, UsageSubject};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tddy_cli_sessions::cli_session_manager::CliSessionManager;
use tddy_core::{write_session_metadata, SessionMetadata};
use tddy_daemon_kernel::user_paths::home_dir_for_user;
use tddy_rpc::{Response, Status};
use tddy_service::proto::session::start_phase::Step as StartStep;
use tddy_service::proto::session::{ResumeMode, ResumeSessionRequest, ResumeSessionResponse};
use tddy_session_files::attachment_progress::AttachmentProgressSink;

impl crate::launch_ports::LaunchSessions {
    /// The resume of a CLI harness session: a split session's re-derived wiring, the session's
    /// commit identity and its owner's vault, then [`resume_cli_harness_session`]. Each slow step
    /// is reported to the resume's progress sink as it runs (`#live-truth` 2/5); `REATTACH_ONLY`
    /// refuses instead of relaunching the agent.
    pub(crate) async fn resume_cli_harness(
        &self,
        kind: CliSessionType,
        os_user: &str,
        req: &ResumeSessionRequest,
        sessions_base: &Path,
        mut metadata: SessionMetadata,
        reporting: &ResumeReporting<'_>,
    ) -> Result<Response<ResumeSessionResponse>, Status> {
        let progress = reporting.progress;
        let mode = reporting.mode;
        let session_dir =
            tddy_core::session_lifecycle::unified_session_dir_path(sessions_base, &req.session_id);
        // Held until this returns, either way (see `resume_guard`).
        let _claim = claim_the_main_launch(&self.cli_manager, &req.session_id).await?;
        log_resuming(kind.name, &req.session_id, remote_host_of(&metadata));
        let caller = (self.user_resolver)(&req.session_token).unwrap_or_default();
        // A target session recorded before owner subjects were kept gains the resume's caller
        // as its owner, so a later caller-less re-attach can resolve its target (D3).
        if metadata.target.is_some()
            && metadata
                .owner_subject
                .as_deref()
                .is_none_or(|owner| owner.trim().is_empty())
            && !caller.trim().is_empty()
        {
            metadata.owner_subject = Some(caller.clone());
        }
        let target_shell = self.resumed_target_shell(req, &metadata)?;
        let tmux_location = target_shell.as_ref().map(|_| {
            Arc::new(crate::remote_agent_launch::TargetTmux::new(
                session_dir.to_path_buf(),
                caller.clone(),
                self.tab_target_shell(),
            )) as tddy_cli_sessions::tmux_location::SharedTmuxLocation
        });
        // The tmux probe the re-attach-only refusal and the phase reporting share: does the
        // recorded tmux session still hold a running agent? `None` for a session that runs no
        // tmux agent — its resume places its files and starts its agent afresh, phases of
        // their own.
        let tmux_agent =
            the_recorded_tmux_agent_state(os_user, &req.session_id, &metadata, &target_shell).await;
        if mode == ResumeMode::ReattachOnly && !matches!(tmux_agent, TmuxAgentState::Running) {
            return Err(the_reattach_only_refusal(&tmux_agent, &req.session_id));
        }
        if tmux_agent.is_a_tmux_run() {
            progress.begin_phase(StartStep::Reattach);
        }
        // Every command the resume runs on its target is reported while the resume's progress
        // stream is open, as a start's are.
        let target_shell = target_shell.map(|shell| {
            Arc::new(crate::cli_session_worktree::recorded_by(shell, progress))
                as Arc<dyn tddy_remote_shell::RemoteShell>
        });
        let split = self
            .resumed_split_wiring(os_user, req, sessions_base, &session_dir, &metadata)
            .await?;
        self.settle_a_tmux_agents_unwatched_exit(&kind, os_user, req, &session_dir, &metadata)
            .await?;
        // The previous run's recorder may still be writing the token it printed as it exited.
        metadata.harness_resume_token =
            settled_resume_token(&self.cli_manager, &req.session_id, &session_dir).await?;
        let session_agent = self
            .agent_to_launch(kind.clone(), &target_shell, metadata.tmux_session.is_some())
            .await?;
        // A resumed target session first asks whether the key its git uses there still works
        // without this machine (`#target-key` 1/3) — before anything is re-wired. A resume may
        // always ask its caller for the key's passphrase and load it into the target's agent
        // (`#key-unlock` 1/7); with no askpass endpoint it fails fast.
        let prompting = match self.askpass.as_deref() {
            Some(endpoint) if !caller.trim().is_empty() => {
                tddy_ssh_key::KeyPrompting::AskOperator {
                    operator: &caller,
                    asker: endpoint,
                    // A resume is a start the operator just pressed (`PromptWait::AtStart`), about
                    // this session's own git on the target.
                    wait: tddy_ssh_key::PromptWait::AtStart,
                    context: tddy_ssh_key::PromptContext {
                        session_id: Some(req.session_id.clone()),
                        operation: tddy_ssh_key::KeyOperation::AgentGit,
                    },
                }
            }
            _ => tddy_ssh_key::KeyPrompting::FailFast,
        };
        let loading = self.the_target_key_loading();
        crate::target_start_agent::settle_the_resumed_git_key_on_the_target(
            target_shell.as_deref(),
            metadata.repo_path.as_deref(),
            prompting,
            &loading,
        )
        .await?;
        let identity = self.host.session_identity(
            os_user,
            &req.session_id,
            &metadata.project_id,
            &req.session_token,
        );
        // A split agent runs in its context directory, standing in for the checkout it does not have.
        let worktree = resumed_worktree(&session_dir, &metadata, &split);
        // A worktree that is gone leaves nothing to resume: refused before anything is re-wired.
        // A target session's worktree is on its target, not on this host: the launch through the
        // port is what finds it gone there.
        if metadata.target.is_none() {
            refuse_a_resume_without_its_worktree(kind.name, &worktree)?;
        }
        let wiring = self
            .resumed_session_wiring(
                &session_agent.agent,
                &metadata,
                &session_dir,
                &worktree,
                os_user,
                &req.session_token,
                identity.github_credential,
                identity.ssh_key,
                // A split agent's process runs model-authored code joined to its room over its
                // own split transport: the session tool transport is none of its process's.
                split.is_none(),
            )
            .await?;
        let tab_worktree = worktree.clone();
        let resumed = resume_cli_harness_session(
            &session_agent,
            &self.cli_manager,
            &self.host.session_account_access(&req.session_token),
            ResumedSession {
                session_id: &req.session_id,
                session_dir: &session_dir,
                meta: metadata,
                worktree,
                // A split agent has no checkout: its commits are made by the tools on the codebase
                // daemon, never by this process's environment.
                git_environment: if split.is_some() {
                    Vec::new()
                } else {
                    identity.git_environment
                },
                split,
                os_user,
                wiring,
                tddy_data_dir: &self.tddy_data_dir,
                fs: std::sync::Arc::clone(&self.fs),
                startup_window: self.config.spawn_startup_grace_period(),
                start_timeout: self.config.remote_agent_start_timeout(),
                hook_delivery: self.hook_report_delivery.clone(),
                hook_followers: self.remote_hook_followers.clone(),
                target_shell,
                tmux_location,
                progress,
                // A living tmux session is re-attached, not relaunched: its resume reports no
                // file-placing or agent steps, because it runs none of them.
                tmux_relives: matches!(tmux_agent, TmuxAgentState::Running),
                reattach_only: mode == ResumeMode::ReattachOnly,
            },
        )
        .await?;
        if matches!(tmux_agent, TmuxAgentState::Running) {
            // Only a re-attach ends its step: a resume that went on to relaunch the agent left
            // the re-attach it probed for without one.
            progress.end_phase(StartStep::Reattach);
        }
        let mut resumed = resumed.into_inner();
        resumed.restored_tabs = self
            .restore_roster_on_resume(os_user, req, &session_dir, &tab_worktree)
            .await;
        Ok(Response::new(resumed))
    }

    /// The shell a resumed target session's worktree is reached through, `None` for a host session.
    fn resumed_target_shell(
        &self,
        req: &ResumeSessionRequest,
        metadata: &SessionMetadata,
    ) -> Result<Option<Arc<dyn tddy_remote_shell::RemoteShell>>, Status> {
        let Some(target) = &metadata.target else {
            return Ok(None);
        };
        crate::opencode_cli_spawn::session_start::shell_for_session_target(
            target,
            &(self.user_resolver)(&req.session_token).unwrap_or_default(),
            self.coder_credentials.as_ref(),
        )
        .map(Some)
    }

    async fn resumed_split_wiring(
        &self,
        os_user: &str,
        req: &ResumeSessionRequest,
        sessions_base: &Path,
        session_dir: &Path,
        metadata: &SessionMetadata,
    ) -> Result<Option<tddy_session_split::split_session::SplitAgentWiring>, Status> {
        // Nothing of a split session's tool transport survives a stop, and its roster lives beside
        // its codebase: both are re-derived from the persisted pairing (with a fresh join token),
        // and a codebase host that cannot be read refuses the resume. `None` for a co-located one.
        let split = self
            .split_sessions
            .resume_split_wiring(
                metadata,
                os_user,
                sessions_base,
                session_dir,
                &req.session_id,
                &req.session_token,
            )
            .await?;
        Ok(split)
    }

    async fn settle_a_tmux_agents_unwatched_exit(
        &self,
        kind: &CliSessionType,
        os_user: &str,
        req: &ResumeSessionRequest,
        session_dir: &Path,
        metadata: &SessionMetadata,
    ) -> Result<(), Status> {
        // A target session's tmux runs on its target: there is no pane here to settle.
        if metadata.tmux_session.is_some() && metadata.target.is_none() {
            // A tmux-run agent that exited unwatched left its token on its kept pane.
            crate::cli_harness_tmux::settle_unwatched_agent_exit(
                &self.cli_manager,
                Some(&*self.coding_agents),
                os_user,
                &req.session_id,
                kind.name,
                session_dir,
            )
            .await?;
        }
        Ok(())
    }
}

fn resumed_worktree(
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
struct ResumedSession<'a> {
    session_id: &'a str,
    session_dir: &'a Path,
    meta: SessionMetadata,
    /// Where the agent resumes: its worktree, or a split agent's context directory.
    worktree: PathBuf,
    /// The project's account identity pairs the resumed agent's commits carry (empty keeps the
    /// checkout's own, and a split agent's).
    git_environment: Vec<(String, String)>,
    /// A split session's re-derived wiring: its pre-rendered flags (the roster's withdrawals, the
    /// `tddy-tools` registration) and its `TDDY_REMOTE_*` transport, as its split spawn gives them.
    split: Option<tddy_session_split::split_session::SplitAgentWiring>,
    /// The OS user the session runs as, for the child's `HOME`/`PATH` overrides.
    os_user: &'a str,
    /// What the resumed agent is given again: a role's restriction, the managed workflow, notify.
    wiring: ResumedWiring,
    /// Where the main terminal's recording is kept.
    tddy_data_dir: &'a Path,
    /// The filesystem the resume reads and writes through.
    fs: std::sync::Arc<dyn tddy_fs::Fs>,
    /// How long a target session's resumed agent must stay up to count as started.
    startup_window: std::time::Duration,
    /// How long a target session's resumed agent may take to be started there.
    start_timeout: std::time::Duration,
    /// Where a target session's followed hooks are delivered, and the registry its follower is
    /// kept in.
    hook_delivery: Option<Arc<dyn crate::remote_hook_delivery::HookReportDelivery>>,
    hook_followers: crate::remote_hook_follower::RemoteHookFollowers,
    /// The shell that reaches the session's target, resolved from its recorded target.
    target_shell: Option<Arc<dyn tddy_remote_shell::RemoteShell>>,
    /// Where the resumed agent's tmux session lives on its target (`#target-reconnect` 2/3).
    tmux_location: Option<tddy_cli_sessions::tmux_location::SharedTmuxLocation>,
    /// Where the resume's progress goes: a streaming client's, or nowhere on the unary path.
    progress: &'a AttachmentProgressSink,
    /// Whether the agent's tmux session lives, so the launch re-attaches instead of relaunching:
    /// a re-attach reports no file-placing or agent steps, because it runs none of them.
    tmux_relives: bool,
    /// A re-attach-only resume's launch refuses a gone tmux session instead of relaunching, so
    /// the mode's promise holds even when the tmux dies between this resume's two probes.
    reattach_only: bool,
}

/// A session whose worktree is gone has nothing for its agent to continue.
fn refuse_a_resume_without_its_worktree(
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

/// Resume a CLI harness session: the agent's spec rendered with `resume` (`--continue`, or its
/// recorded resume token) in its worktree, with its provider route re-resolved from the vault as it
/// stands now. Refused when the worktree is gone — there is nothing for `--continue` to continue.
async fn resume_cli_harness_session(
    session_agent: &CliSessionAgent,
    cli_manager: &Arc<CliSessionManager>,
    account_access: &SessionAccountAccess,
    session: ResumedSession<'_>,
) -> Result<Response<ResumeSessionResponse>, Status> {
    let CliSessionAgent { kind, agent, .. } = session_agent;
    let kind = kind.clone();
    let ResumedSession {
        session_id,
        session_dir,
        meta,
        worktree: worktree_path,
        git_environment,
        split,
        os_user,
        mut wiring,
        tddy_data_dir,
        startup_window,
        start_timeout,
        hook_delivery,
        fs,
        hook_followers,
        target_shell,
        tmux_location,
        progress,
        tmux_relives,
        reattach_only,
    } = session;
    let SplitLaunchParts {
        args: split_args,
        env: split_env,
        pointer: session_pointer,
    } = split_launch_parts(split, &wiring)?;

    let route = resume_cli_route(account_access, &agent.spec, session_dir)?;
    let (on_exit, token_arm) = resume_token_recorder(
        session_dir.to_path_buf(),
        resume_token_adapter(&agent.spec)?,
    );
    let spec = &agent.spec;
    let conversation = resumed_or_adopted_conversation(
        ConversationStart {
            spec,
            binary: &agent.tool.binary,
            env_base: &agent.env_base,
            worktree: &worktree_path,
            env: &git_environment,
            session_id,
            target: target_shell.as_ref().map(|shell| ConversationTarget {
                shell,
                command: &agent.tool.command,
            }),
        },
        &meta,
    )
    .await?;
    let remote_host = remote_host_of(&meta);
    hooks_append_to_the_target_log(&meta, &worktree_path, &mut wiring);
    let toolset = std::mem::take(&mut wiring.toolset);
    let hook_params = wiring.hook_params(spec, session_id, os_user, &route.plain_env);
    let mut slots = render_host_launch_slots(
        agent,
        &worktree_path,
        session_dir,
        HostLaunchSlots {
            toolset,
            hooks: hook_params,
            system_prompt_file: wiring.system_prompt_file.as_deref(),
            session_id: Some(session_id.to_string()),
            ..HostLaunchSlots::default()
        },
    )?;
    slots.argv_extra.extend(split_args);
    let carried_effort = effort_launch(spec, meta.effort.as_deref().unwrap_or_default());
    slots.argv_extra.extend(wiring.extra_args);
    slots.argv_extra.extend(carried_effort.args);
    slots.argv_extra.extend(route.args);
    // The agent's files are placed again only when the agent is relaunched: a re-attached
    // agent's files are already where its running process reads them (`#live-truth` 2/5).
    if !tmux_relives {
        progress.begin_phase(StartStep::SessionFiles);
    }
    let pointer = super::start_steps::place_slot_files_and_pointer(
        &*fs,
        spec,
        &worktree_path,
        &target_shell,
        session_pointer.as_ref(),
        remote_host,
        &mut slots,
    )
    .await?;
    if !tmux_relives {
        progress.end_phase(StartStep::SessionFiles);
    }
    let on_exit = removing_session_pointer_on_exit(
        std::sync::Arc::clone(&fs),
        on_exit,
        pointer,
        meta.tmux_session.is_some(),
    );
    let mut env = git_environment;
    env.extend(split_env);
    env.extend(wiring.env);
    env.extend(carried_effort.env);
    env.extend(route.env);
    // The node launcher is a path of this host: a target runs its own agent, found by its name.
    let launcher = match &target_shell {
        Some(_) => None,
        None => node_launcher_of(&agent.tool.binary),
    };
    let params = harness_template_params(&conversation.bound(HarnessLaunch {
        model: meta.model.as_deref().unwrap_or_default(),
        resume: true,
        node_launcher: launcher.as_ref(),
        ..HarnessLaunch::default()
    }));
    record_the_resumed_usage_context(
        session_dir,
        &meta,
        &worktree_path,
        os_user,
        spec,
        &conversation,
    )?;
    // The agent is started again only when the resume relaunches it: a re-attached agent is
    // already running (`#live-truth` 2/5). A relaunch can be quiet longer than a relay allows,
    // so it speaks up on a timer while it runs.
    if !tmux_relives {
        progress.begin_phase(StartStep::Agent);
    }
    let launched = with_activity_keepalive(
        progress,
        START_KEEPALIVE_INTERVAL,
        STARTING_ACTIVITY,
        launch(
            &*fs,
            cli_manager,
            HarnessSession::new(session_id, &worktree_path, session_dir, os_user),
            HarnessSpecLaunch {
                agent,
                params: &params,
                slots: &slots,
                kind: kind.name,
                model: "",
                env,
                on_exit,
                remote: target_shell.clone().map(|shell| HarnessRemote {
                    shell,
                    pointer: session_pointer.clone(),
                    startup_window,
                    start_timeout,
                    hook_token: meta.hook_token.clone(),
                    hook_delivery: hook_delivery.clone(),
                    hook_followers: hook_followers.clone(),
                    tmux_location: tmux_location.clone(),
                }),
                followers: HarnessFollowers::new(hook_delivery.clone(), hook_followers.clone()),
            },
            HarnessRun::resume(meta.tmux_session.is_some(), reattach_only),
        ),
    )
    .await?;
    if !tmux_relives {
        progress.end_phase(StartStep::Agent);
    }
    if let Some(workflow) = wiring.workflow {
        cli_manager
            .attach_managed_workflow(session_id, workflow)
            .await;
    }
    crate::claude_cli_spawn::record_main_terminal(cli_manager, tddy_data_dir, session_id).await;

    let (pid, host) = (launched.pid, remote_host.map(str::to_owned));
    record_the_resumed_session(session_dir, meta, conversation, launched)?;
    // Armed only once the metadata is on disk, for the same reason as the start.
    token_arm.arm();
    log_resumed(kind.name, session_id, host.as_deref(), pid);

    resumed_session_response(session_id)
}

fn remote_host_of(meta: &SessionMetadata) -> Option<&str> {
    crate::remote_agent_launch::target_config_host(meta.target.as_ref()).or_else(|| {
        meta.ssh_config_host
            .as_deref()
            .filter(|alias| !alias.is_empty())
    })
}

/// How a resume reports its progress (`#live-truth` 2/5): the sink its steps are reported to,
/// and the mode that decides whether it may relaunch the agent at all.
pub(crate) struct ResumeReporting<'a> {
    pub(crate) progress: &'a AttachmentProgressSink,
    pub(crate) mode: ResumeMode,
}

/// Whether a resume's recorded tmux session still holds a running agent, and why not when it
/// does not (`#live-truth` 2/5). The re-attach-only refusal and the phase reporting both decide
/// from this one probe, so a resume reports and refuses from the same fact.
enum TmuxAgentState {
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
    fn is_a_tmux_run(&self) -> bool {
        !matches!(self, Self::NoTmuxAgent)
    }
}

/// [`TmuxAgentState`] of the tmux session `metadata` records, probed where it runs: this host's
/// tmux for a host session, the session's target's tmux through its recorded target for a target
/// one. The probe runs through `target_shell` as given — a recorded one reports the probe the
/// way it reports every other command the resume runs on its target.
async fn the_recorded_tmux_agent_state(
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
fn the_reattach_only_refusal(state: &TmuxAgentState, session_id: &str) -> Status {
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

fn hooks_append_to_the_target_log(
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

fn record_the_resumed_usage_context(
    session_dir: &Path,
    meta: &SessionMetadata,
    worktree_path: &Path,
    os_user: &str,
    spec: &tddy_coding_agent_specs::CodingAgentSpec,
    conversation: &crate::cli_agent_steps::conversation::LaunchConversation,
) -> Result<(), Status> {
    record_usage_context(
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

fn record_the_resumed_session(
    session_dir: &Path,
    meta: SessionMetadata,
    conversation: crate::cli_agent_steps::conversation::LaunchConversation,
    launched: super::harness_launch::LaunchedHarness,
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
    write_session_metadata(session_dir, &updated)
        .map_err(|e| Status::internal(format!("failed to update session metadata: {e}")))?;
    Ok(())
}

fn resumed_session_response(session_id: &str) -> Result<Response<ResumeSessionResponse>, Status> {
    Ok(Response::new(ResumeSessionResponse {
        session_id: session_id.to_string(),
        livekit_room: String::new(),
        livekit_url: String::new(),
        livekit_server_identity: String::new(),
        restored_tabs: Vec::new(),
    }))
}

/// What a split session adds to a resume's launch.
struct SplitLaunchParts {
    args: Vec<String>,
    env: Vec<(String, String)>,
    pointer: Option<tddy_core::session_pointer::SessionPointer>,
}

/// A split session's extra flags, its env and its pointer: the pointer is the one its wiring was
/// re-derived with; any other session's is the one its own wiring carries. Which one is decided by
/// the session's kind, never by absence: a split session whose wiring carries no pointer is refused.
fn split_launch_parts(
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
