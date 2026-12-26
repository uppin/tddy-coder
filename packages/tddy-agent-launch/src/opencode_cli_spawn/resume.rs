//! Resuming a CLI harness session: its re-derived wiring, its worktree and the agent restarted on
//! it.

mod session_record;
mod tmux_probe;

use super::resume_guard::{claim_the_main_launch, log_resumed, log_resuming};
use crate::agent_token_renewal::SessionTokenRenewal;
use crate::cli_agent_steps::conversation::ConversationStart;
use crate::cli_agent_steps::conversation::ConversationTarget;
use crate::cli_agent_steps::conversation::{resumed_or_adopted_conversation, session_user_shell};
use crate::cli_agent_steps::host_launch_slots::render_host_launch_slots;
use crate::cli_agent_steps::host_launch_slots::HostLaunchSlots;
use crate::cli_resume_token::{resume_token_recorder, settled_resume_token};
use crate::cli_route_launch::resume_cli_route;
use crate::cli_session_pointer::removing_session_pointer_on_exit;
use crate::cli_session_pointer::{PlacedSessionPointer, PointerHost, PointerPlacement};
use crate::cursor_from_spec::node_launcher_of_on;
use crate::effort_launch::effort_launch;
use crate::harness_from_spec::{
    harness_template_params, resume_token_adapter, CliSessionAgent, CliSessionType, HarnessLaunch,
};
use crate::opencode_cli_spawn::harness_launch::{
    launch, HarnessFollowers, HarnessRemote, HarnessRun, HarnessSession, HarnessSpecLaunch,
};
use crate::opencode_cli_spawn::resume::session_record::hooks_append_to_the_target_log;
use crate::opencode_cli_spawn::resume::session_record::record_the_resumed_session;
use crate::opencode_cli_spawn::resume::session_record::record_the_resumed_usage_context;
use crate::opencode_cli_spawn::resume::session_record::refuse_a_resume_without_its_worktree;
use crate::opencode_cli_spawn::resume::session_record::resumed_session_response;
use crate::opencode_cli_spawn::resume::session_record::resumed_worktree;
use crate::opencode_cli_spawn::resume::session_record::split_launch_parts;
use crate::opencode_cli_spawn::resume::session_record::ResumedSession;
use crate::opencode_cli_spawn::resume::session_record::SplitLaunchParts;
use crate::opencode_cli_spawn::resume::tmux_probe::the_reattach_only_refusal;
use crate::opencode_cli_spawn::resume::tmux_probe::the_recorded_tmux_agent_state;
use crate::opencode_cli_spawn::resume::tmux_probe::TmuxAgentState;
use crate::session_acting_identity::SessionAccountAccess;
use crate::start_keepalive::{
    with_activity_keepalive, STARTING_ACTIVITY, START_KEEPALIVE_INTERVAL,
};
use std::path::Path;
use std::sync::Arc;
use tddy_cli_sessions::cli_session_manager::CliSessionManager;
use tddy_core::SessionMetadata;
use tddy_git_exec_contract::GitProgram;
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
        // A locked vault is asked for once, up front, so the resume resolves its account against
        // an open one (`#vault-prompt` 5/5).
        self.settle_vault_before_resume(&req.session_token, &req.session_id)
            .await?;
        log_resuming(kind.name, &req.session_id, remote_host_of(&metadata));
        let caller = (self.user_resolver)(&req.session_token).unwrap_or_default();
        // A session recorded before owner subjects were kept gains the resume's caller as its
        // owner, so a later caller-less re-attach can resolve its target or settle its key (D3).
        if metadata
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
            settled_resume_token(&*self.fs, &self.cli_manager, &req.session_id, &session_dir)
                .await?;
        let session_agent = self
            .agent_to_launch(
                kind.clone(),
                &target_shell,
                metadata.tmux_session.is_some(),
                os_user,
            )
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
            &self.git_program()?,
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
                legacy_connect: req.legacy_connect,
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
                &self.fs,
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

/// Resume a CLI harness session: the agent's spec rendered with `resume` (`--continue`, or its
/// recorded resume token) in its worktree, with its provider route re-resolved from the vault as it
/// stands now. Refused when the worktree is gone — there is nothing for `--continue` to continue.
async fn resume_cli_harness_session(
    git: &GitProgram,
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
        legacy_connect,
    } = session;
    let fs = &fs;
    let SplitLaunchParts {
        args: split_args,
        env: split_env,
        pointer: session_pointer,
    } = split_launch_parts(split, &wiring)?;

    let route = resume_cli_route(&**fs, account_access, &agent.spec, session_dir)?;
    let (on_exit, token_arm) = resume_token_recorder(
        fs,
        session_dir.to_path_buf(),
        resume_token_adapter(&agent.spec)?,
    );
    let spec = &agent.spec;
    let as_user = session_user_shell(fs, os_user);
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
            as_user: as_user
                .as_ref()
                .map(|shell| shell as &dyn tddy_remote_shell::RemoteShell),
        },
        &meta,
    )
    .await?;
    let remote_host = remote_host_of(&meta);
    hooks_append_to_the_target_log(&meta, &worktree_path, &mut wiring);
    let toolset = std::mem::take(&mut wiring.toolset);
    let hook_params = wiring.hook_params(spec, session_id, os_user, &route.plain_env);
    let mut slots = render_host_launch_slots(
        &**fs,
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
    // The gate is decided before anything is placed: a host with a tailored script takes the
    // one call, so the slot files, the session files and the pointer stay unplaced here — the
    // script places them all from the manifest. Anything else takes the many-call path,
    // exactly as today. The script is the host's, cached in the tddy home holding this
    // session whichever session put it; a launch scripts file that cannot be read fails the
    // resume.
    let tddy_home = crate::launch_manifest::tddy_home_of_session_dir(session_dir)
        .map_err(|err| Status::internal(format!("session {session_id}: {err}")))?;
    let launch_scripts = tddy_host_roster::LaunchScriptStore::new(std::sync::Arc::clone(&fs));
    let launch_gate = crate::launch_manifest::gate_for_launch(
        &launch_scripts,
        &tddy_home,
        session_id,
        meta.target.as_ref(),
        legacy_connect,
    )
    .map_err(|err| Status::failed_precondition(format!("session {session_id}: {err}")))?;
    let real_tddy_tools = crate::cli_harness_jail::agent_tddy_tools(agent)?;
    let agent_home =
        crate::agent_session_home::agent_session_home_for(fs, os_user, session_id, session_dir)?;
    let placement = PointerPlacement {
        session_dir,
        session_id,
        real_tddy_tools: std::path::Path::new(&real_tddy_tools),
    };
    // The target's session tooling, resolved once for a one-call resume: the script-placed
    // pointer's removal path and the manifest's session files both need the target-absolute home.
    let mut target_tooling = None;
    if matches!(
        launch_gate,
        crate::launch_manifest::TargetLaunchGate::OneCall { .. }
    ) {
        if let Some(shell) = target_shell.as_ref() {
            target_tooling = Some(
                crate::slot_files_over_shell::resolve_target_session_tooling(shell.as_ref())
                    .await?,
            );
        }
    }
    let pointer = if matches!(
        launch_gate,
        crate::launch_manifest::TargetLaunchGate::OneCall { .. }
    ) {
        // What removes the script-placed pointer when the agent exits: the session-home path the
        // script writes, with the shell that reaches it.
        match (
            &session_pointer,
            target_shell.as_ref(),
            target_tooling.as_ref(),
        ) {
            (Some(_), Some(shell), Some(tooling)) => Some(PlacedSessionPointer {
                path: std::path::PathBuf::from(format!(
                    "{}/.tddy/sessions/{}/session.json",
                    tooling.home, session_id
                )),
                bin_dir: Some(std::path::PathBuf::from(format!(
                    "{}/.tddy/sessions/{}/bin",
                    tooling.home, session_id
                ))),
                host: PointerHost::Remote {
                    shell: std::sync::Arc::clone(shell),
                },
            }),
            _ => None,
        }
    } else {
        super::start_steps::place_slot_files_and_pointer(
            git,
            &**fs,
            spec,
            &worktree_path,
            &target_shell,
            session_pointer.as_ref(),
            &placement,
            remote_host,
            &mut slots,
            as_user
                .as_ref()
                .map(|shell| shell as &dyn tddy_remote_shell::RemoteShell),
            &agent_home,
        )
        .await?
    };
    if !tmux_relives {
        progress.end_phase(StartStep::SessionFiles);
    }
    // The agent finds its session through the per-session wrapper: the placed `bin` directory
    // goes first on its `PATH` — for a one-call resume this same env becomes the manifest's.
    let placed_bin_dir = pointer.as_ref().and_then(|placed| placed.bin_dir.clone());
    let in_tmux = meta.tmux_session.is_some();
    let on_exit =
        removing_session_pointer_on_exit(std::sync::Arc::clone(&fs), on_exit, pointer, in_tmux);
    let on_exit = SessionTokenRenewal::cancelling_on_exit(on_exit, &wiring.token_renewal, in_tmux);
    let mut env = git_environment;
    env.extend(split_env);
    env.extend(wiring.env);
    env.extend(carried_effort.env);
    env.extend(route.env);
    if let Some(bin_dir) = placed_bin_dir.as_ref() {
        tddy_core::session_pointer::prepend_path_entry(&mut env, bin_dir);
    }
    // The node launcher is a path of this host: a target runs its own agent, found by its name.
    let launcher = match &target_shell {
        Some(_) => None,
        None => node_launcher_of_on(&**fs, &agent.tool.binary),
    };
    let params = harness_template_params(&conversation.bound(HarnessLaunch {
        model: meta.model.as_deref().unwrap_or_default(),
        resume: true,
        node_launcher: launcher.as_ref(),
        ..HarnessLaunch::default()
    }));
    // The worktree set travels in the manifest; an empty set leaves the resume
    // byte-identical to node 3's. The repository is what the session's worktree was cut
    // from, as its registered project names it; an unregistered project carries none.
    let worktree_scripts = if target_shell.is_some() {
        let repo_url = tddy_session_split::service_util::find_registered_project(
            &**fs,
            tddy_data_dir,
            os_user,
            &meta.project_id,
        )
        .ok()
        .map(|(_, project)| project.git_url)
        .unwrap_or_default();
        crate::launch_manifest::worktree_scripts_for_launch(
            &launch_scripts,
            &tddy_home,
            meta.target.as_ref(),
            &repo_url,
        )
        .map_err(|err| Status::failed_precondition(format!("session {session_id}: {err}")))?
    } else {
        Vec::new()
    };
    record_the_resumed_usage_context(
        &**fs,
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
                    target_tooling,
                    startup_window,
                    start_timeout,
                    launch_gate,
                    worktree_scripts,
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
    SessionTokenRenewal::keep_running(wiring.token_renewal.take());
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
    record_the_resumed_session(&**fs, session_dir, meta, conversation, launched)?;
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
