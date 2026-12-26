//! Start and resume of a CLI coding agent that is cut a worktree of its own — OpenCode
//! (`opencode-cli`), Muse Code (`muse-cli`) and Warp (`warp-cli`) — for the launch topic. The agent is
//! its spec (`tddy-coding-agent-specs`): its argv is the spec's `run:` template, rendered by
//! [`launch_host_pty`] over [`harness_template_params`]; its route is the spec's `route` section; its
//! resume token is read by the spec's `resume` adapter. Nothing here is particular to one of them.
//!
//! The same shape as a Cursor session — a daemon-cut worktree, a PTY relayed over the daemon's own
//! connection — minus what these agents have no counterpart of: no hooks are installed, no chat id is
//! minted (a resume is `--continue` in the worktree, and a session owns its worktree), and the session
//! is never sandboxed here (the jail is `svc_start_sandboxed_cli_harness_session`).
//!
//! A chosen provider account is applied as a route ([`start_cli_route`]): any file it generates
//! (OpenCode's `opencode.json`) lives in the session directory, its key reaches the child's
//! environment only.
//!
//! Feature docs: `docs/ft/daemon/{opencode,muse,warp}-cli-session.md` (`#agent-tools 8/12`).

mod harness_followers;
mod harness_launch;
pub mod restore_tabs;
pub(crate) mod resume;
mod resume_guard;
pub(crate) mod session_start;
mod start_steps;

use std::sync::Arc;
use tddy_git_exec_contract::GitProgram;

use tddy_core::output::SESSIONS_SUBDIR;
use tddy_core::{write_session_metadata_on, SessionMetadata};
use tddy_daemon_kernel::user_paths::home_dir_for_user;
use tddy_rpc::{Response, Status};
use tddy_service::proto::session::start_phase::Step as StartStep;
use tddy_service::proto::session::StartSessionResponse;
use tddy_worktree_service::branch_intent::BranchIntentRequest;

use crate::agent_token_renewal::{begin_session_token_renewal, SessionTokenRenewal};
use crate::cli_agent_steps::conversation::{
    refuse_a_role_the_agent_cannot_hold, session_user_shell, start_conversation, ConversationStart,
    ConversationTarget,
};
use crate::cli_agent_steps::host_launch_slots::{render_host_launch_slots, HostLaunchSlots};
use crate::cli_agent_steps::{wire_session_agent, SessionWiringInputs};
use crate::cli_resume_token::resume_token_recorder;
use crate::cli_route_launch::{routed_launch_model, start_cli_route};
use crate::cli_session_pointer::removing_session_pointer_on_exit;
use crate::cli_session_pointer::{PlacedSessionPointer, PointerHost, PointerPlacement};
use crate::cli_session_worktree::{
    provision_cli_worktree, semantic_index_env, CliWorktree, CliWorktreeStart,
};
use crate::effort_launch::effort_launch;
use crate::harness_from_spec::{harness_template_params, resume_token_adapter, HarnessLaunch};
use crate::opencode_cli_spawn::session_start::{shell_for_session_target, CliSessionStart};
use crate::usage_context::{record_usage_context, UsageSubject};
use harness_followers::HarnessFollowers;
use harness_launch::{launch, HarnessRemote, HarnessRun, HarnessSession, HarnessSpecLaunch};
use start_steps::{
    log_hooks_on_the_target, node_launcher_for, place_slot_files_and_pointer,
    report_the_started_session,
};

pub(crate) async fn start_cli_harness_session(
    git: &GitProgram,
    start: CliSessionStart<'_>,
) -> Result<Response<StartSessionResponse>, Status> {
    let CliSessionStart {
        fs,
        kind,
        agent,
        config,
        tddy_data_dir,
        agent_tool_socket,
        cli_manager,
        os_user,
        session_id,
        session_token,
        sessions_base,
        model,
        project_id,
        repo_path,
        branch_worktree_intent,
        new_branch_name,
        selected_integration_base_ref,
        selected_branch_to_work_on,
        work_queue_parent,
        orchestrator,
        reports_to,
        initial_prompt,
        agents,
        semantic_index,
        create_remote_branch,
        task_registry,
        agent_clones,
        account_access,
        route_sources,
        progress,
        run_in_tmux,
        permission_mode,
        dangerously_skip_permissions,
        effort,
        ssh_config_host,
        target,
        subject,
        coder_credentials,
        hook_delivery,
        hook_followers,
        managed_codebase,
        managed,
        role,
        session_tool_token,
        renewal_site,
        legacy_connect,
        worktree_cut,
    } = start;
    let fs = &fs;
    let project_id = project_id.trim();
    let repo_path = repo_path.trim();
    let ssh_alias = ssh_config_host.trim();
    // The checkout's host: the target the agent runs on, or the ssh exec host. The two are
    // mutually exclusive (refused at the start), so one alias names where the worktree is cut,
    // the slot files are written and the pointer is placed.
    let checkout_alias =
        crate::remote_agent_launch::target_config_host(target.as_ref()).unwrap_or(ssh_alias);
    // Resolved before anything is cut: a Coder target whose vault is locked, or whose account
    // the vault does not hold, refuses the start here rather than after a worktree exists.
    let target_shell = target
        .as_ref()
        .map(|target| shell_for_session_target(target, &subject, coder_credentials.as_ref()))
        .transpose()?;
    let spec = &agent.spec;
    let role_name = role.name;
    refuse_a_role_the_agent_cannot_hold(spec, role_name)?;

    let session_dir = sessions_base.join(SESSIONS_SUBDIR).join(session_id);
    fs.create_dir_all(&session_dir)
        .map_err(|e| Status::internal(format!("failed to create session dir: {e}")))?;

    // Resolved before anything is cut or spawned: an account that is missing, locked or cannot
    // serve the agent fails the start, and the agent never silently runs on its own setup instead.
    let route = start_cli_route(
        &**fs,
        account_access,
        &agent.spec,
        route_sources,
        model,
        &session_dir,
    )?;

    let intent = tddy_session_split::service_util::write_initial_changeset(
        &**fs,
        session_id,
        &BranchIntentRequest {
            branch_worktree_intent,
            new_branch_name,
            selected_integration_base_ref,
            selected_branch_to_work_on,
        },
        crate::harness_from_spec::cli_branch_intent(kind.clone(), &agent.spec),
        None,
        &session_dir,
        orchestrator
            .or_else(|| work_queue_parent.as_orchestrator_link())
            .as_ref(),
        managed.as_ref().map(|managed| managed.recipe.as_ref()),
    )?;

    let CliWorktree {
        path: worktree_path,
        project,
    } = provision_cli_worktree(
        git,
        &*fs,
        &CliWorktreeStart {
            session_type: kind.name,
            session_role: role.name,
            cut_label: "start_cli_harness_session: create worktree",
            session_id,
            session_dir: &session_dir,
            sessions_base: &sessions_base,
            tddy_data_dir,
            os_user,
            project_id,
            repo_path,
            branch_worktree_intent,
            new_branch_name,
            selected_integration_base_ref,
            selected_branch_to_work_on,
            create_remote_branch,
            intent,
            timeout: config.spawn_worker_request_timeout(),
            ssh_alias: checkout_alias,
            shell: target_shell.clone(),
        },
        &work_queue_parent,
        progress,
        worktree_cut.as_ref(),
    )
    .await?;

    // The start's later calls on its target (the conversation, the slot files, the pointer, the
    // trust write, the launch) are listed on its record as the worktree step's are.
    let target_shell = target_shell.map(|shell| -> Arc<dyn tddy_remote_shell::RemoteShell> {
        Arc::new(crate::cli_session_worktree::recorded_by(shell, progress))
    });

    // The clones this session's seeded agents read, claimed now: the worktree they mirror exists.
    let seeded_clones = agent_clones
        .claim_for_seed(
            session_id,
            &tddy_session_agents::seed_codebase::SeedCodebase::of_a_starting_session(
                session_dir.clone(),
                worktree_path.clone(),
                project_id,
                // An unsandboxed co-located session enforces no withdrawal.
                false,
            ),
            session_token,
            agents,
        )
        .await?;

    let mut env = semantic_index_env(
        fs,
        tddy_data_dir,
        session_id,
        semantic_index,
        task_registry,
        &session_dir,
        &worktree_path,
        progress,
    )
    .await?;
    // The agent's commits carry the project's account identity; a refusal starts the session under
    // the checkout's own, with the reason logged.
    let identity = account_access.session_identity_in(
        &**fs,
        session_id,
        os_user,
        &session_dir,
        project.as_ref(),
    );
    env.extend(identity.git_environment);
    let recipe_name = managed
        .as_ref()
        .map(|managed| managed.recipe.name().to_string());
    // A session whose agent runs on another host is exported none: the URL and the socket name
    // this daemon's host, which that shell cannot reach — detection would prefer the dead route
    // over the remote one.
    let session_tool_token = session_tool_token.filter(|_| checkout_alias.is_empty());
    let tool_token = session_tool_token.as_deref();
    let agent_home =
        crate::agent_session_home::agent_session_home_for(fs, os_user, session_id, &session_dir)?;
    let renewal =
        begin_session_token_renewal(&renewal_site, session_id, &agent_home, tool_token).await?;
    let mut wiring = wire_session_agent(
        &**fs,
        SessionWiringInputs {
            fs: &*fs,
            spec,
            tddy_tools_path: &crate::cli_harness_jail::agent_tddy_tools(agent)?,
            config,
            tddy_data_dir,
            agent_tool_socket,
            os_user,
            session_id,
            session_dir: &session_dir,
            worktree: &worktree_path,
            managed,
            role,
            github_credential_handler: identity.github_credential,
            ssh_key_handler: identity.ssh_key,
            session_tool_token,
            reports_to: reports_to.as_ref(),
            on_target: target.is_some(),
        },
    )?;

    SessionTokenRenewal::export(&renewal, &mut wiring.env);
    // On a target the agent's hooks append to its hook log there, not to a daemon it cannot
    // reach: the launch creates that log and follows it.
    log_hooks_on_the_target(&target, &worktree_path, &mut wiring);
    let launch_model = routed_launch_model(
        &agent.spec,
        route.as_ref().map(|route| route.args.as_slice()),
        model,
    );
    let (on_exit, token_arm) =
        resume_token_recorder(fs, session_dir.clone(), resume_token_adapter(&agent.spec)?);
    // The role is on disk before the agent exists, so the daemon never reads a home session as
    // ordinary.
    crate::claude_cli_spawn_steps::record_role_of_session_type_before_spawn(
        &**fs,
        &session_dir,
        session_id,
        project_id,
        role_name,
        kind.name,
        &worktree_path,
        managed_codebase,
    )?;
    let as_user = session_user_shell(fs, os_user);
    let conversation = start_conversation(ConversationStart {
        spec,
        binary: &agent.tool.binary,
        env_base: &agent.env_base,
        worktree: &worktree_path,
        env: &env,
        session_id,
        target: target_shell.as_ref().map(|shell| ConversationTarget {
            shell,
            command: &agent.tool.command,
        }),
        as_user: as_user
            .as_ref()
            .map(|shell| shell as &dyn tddy_remote_shell::RemoteShell),
    })
    .await?;
    progress.begin_phase(StartStep::Agent);
    let route = route.unwrap_or_default();
    let remote_host = Some(checkout_alias).filter(|alias| !alias.is_empty());
    let toolset = std::mem::take(&mut wiring.toolset);
    let role_args = std::mem::take(&mut wiring.extra_args);
    let first_prompt = wiring.first_prompt(initial_prompt);
    let hook_params = wiring.hook_params(spec, session_id, os_user, &route.plain_env);
    let mut slots = render_host_launch_slots(
        &**fs,
        agent,
        &worktree_path,
        &session_dir,
        HostLaunchSlots {
            toolset,
            hooks: hook_params,
            system_prompt_file: wiring.system_prompt_file.as_deref(),
            home: None,
            session_id: Some(session_id.to_string()),
        },
    )?;
    let carried_effort = effort_launch(spec, effort);
    slots.argv_extra.extend(role_args);
    slots.argv_extra.extend(carried_effort.args);
    slots.argv_extra.extend(route.args);
    // The gate is decided before anything is placed: a host with a tailored script takes the
    // one call, so the slot files, the session files and the pointer stay unplaced here — the
    // script places them all from the manifest. Anything else takes the many-call path,
    // exactly as today. The script is the host's, cached in this tddy home whichever session
    // put it; a launch scripts file that cannot be read fails the start.
    let launch_scripts = tddy_host_roster::LaunchScriptStore::new(std::sync::Arc::clone(&fs));
    let launch_gate = crate::launch_manifest::gate_for_launch(
        &launch_scripts,
        &sessions_base,
        session_id,
        target.as_ref(),
        legacy_connect,
    )
    .map_err(|err| Status::failed_precondition(format!("session {session_id}: {err}")))?;
    let real_tddy_tools = crate::cli_harness_jail::agent_tddy_tools(agent)?;
    let placement = PointerPlacement {
        session_dir: &session_dir,
        session_id,
        real_tddy_tools: std::path::Path::new(&real_tddy_tools),
    };
    // The target's session tooling, resolved once for a one-call launch: the script-placed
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
            &wiring.session_pointer,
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
                    shell: Arc::clone(shell),
                },
            }),
            _ => None,
        }
    } else {
        place_slot_files_and_pointer(
            git,
            &**fs,
            spec,
            &worktree_path,
            &target_shell,
            wiring.session_pointer.as_ref(),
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
    // The agent finds its session through the per-session wrapper: the placed `bin` directory
    // goes first on its `PATH` — for a one-call launch this same env becomes the manifest's.
    let placed_bin_dir = pointer.as_ref().and_then(|placed| placed.bin_dir.clone());
    let on_exit =
        removing_session_pointer_on_exit(std::sync::Arc::clone(&fs), on_exit, pointer, run_in_tmux);
    let on_exit = SessionTokenRenewal::cancelling_on_exit(on_exit, &renewal, run_in_tmux);
    env.extend(std::mem::take(&mut wiring.env));
    env.extend(carried_effort.env);
    env.extend(route.env);
    if let Some(bin_dir) = placed_bin_dir.as_ref() {
        tddy_core::session_pointer::prepend_path_entry(&mut env, bin_dir);
    }
    // The node launcher is a path of this host: a target runs its own agent, found by its name.
    let launcher = node_launcher_for(&**fs, agent, &target_shell);
    let params = harness_template_params(&conversation.bound(HarnessLaunch {
        model: launch_model,
        prompt: Some(&first_prompt),
        permission_mode: Some(permission_mode),
        dangerously_skip_permissions,
        node_launcher: launcher.as_ref(),
        ..HarnessLaunch::default()
    }));
    // The worktree set travels in the manifest; an empty set leaves the start byte-identical
    // to node 3's. The repository is what this session's worktree was cut from; a
    // client-supplied checkout belongs to no project, so it carries none.
    let worktree_scripts = crate::launch_manifest::worktree_scripts_for_launch(
        &launch_scripts,
        &sessions_base,
        target.as_ref(),
        project
            .as_ref()
            .map(|project| project.git_url.as_str())
            .unwrap_or(""),
    )
    .map_err(|err| Status::failed_precondition(format!("session {session_id}: {err}")))?;
    record_usage_context(
        &**fs,
        &session_dir,
        &spec.id,
        home_dir_for_user(os_user),
        &UsageSubject::new(conversation.usage_id(), model),
        &worktree_path,
    )?;
    let launched = launch(
        &*fs,
        cli_manager,
        HarnessSession::new(session_id, &worktree_path, &session_dir, os_user),
        HarnessSpecLaunch {
            agent,
            params: &params,
            slots: &slots,
            kind: kind.name,
            model: launch_model,
            env,
            on_exit,
            remote: target_shell.clone().map(|shell| HarnessRemote {
                shell,
                pointer: wiring.session_pointer.clone(),
                target_tooling,
                startup_window: config.spawn_startup_grace_period(),
                start_timeout: config.remote_agent_start_timeout(),
                launch_gate,
                worktree_scripts,
                hook_token: wiring.hooks.as_ref().map(|hooks| hooks.hook_token.clone()),
                hook_delivery: hook_delivery.clone(),
                hook_followers: hook_followers.clone(),
                // Resolved per call as the start's caller, so a later unlock is picked up.
                tmux_location: run_in_tmux.then(|| {
                    Arc::new(crate::remote_agent_launch::TargetTmux::new(
                        session_dir.clone(),
                        subject.clone(),
                        Arc::new(crate::tab_target_shell::SessionTargetShells::new(
                            fs.clone(),
                            coder_credentials.clone(),
                        )),
                    )) as tddy_cli_sessions::tmux_location::SharedTmuxLocation
                }),
            }),
            followers: HarnessFollowers::new(hook_delivery.clone(), hook_followers.clone()),
        },
        HarnessRun::start(run_in_tmux),
    )
    .await?;
    SessionTokenRenewal::keep_running(renewal);
    progress.end_phase(StartStep::Agent);
    if let Some(workflow) = wiring.workflow {
        cli_manager
            .attach_managed_workflow(session_id, workflow)
            .await;
    }
    crate::claude_cli_spawn::record_main_terminal(cli_manager, tddy_data_dir, session_id).await;

    let pid = launched.pid;
    let meta = SessionMetadata {
        // The agent runs: the session reads `Started` from its own first record, without
        // waiting for a hook. A Claude start's `SessionStart` hook re-records the same a
        // moment later; a Cursor start's never fires (every Cursor launch resumes its chat,
        // and a resumed launch sends no `sessionStart`), so without this the session would
        // read no status at all until its first prompt's `beforeSubmitPrompt` (`Running`).
        activity_status: Some(
            tddy_core::SessionActivityStatus::Started
                .as_wire()
                .to_string(),
        ),
        tmux_session: launched.tmux_session,
        repo_path: Some(worktree_path.to_string_lossy().to_string()),
        pid: Some(pid),
        model: Some(model.to_string()).filter(|model| !model.is_empty()),
        agents_rev: tddy_session_agents::agent_roster::started_roster_rev(agents),
        agents: agents.to_vec(),
        hook_token: wiring.hooks.map(|hooks| hooks.hook_token),
        recipe: recipe_name.clone(),
        ssh_config_host: Some(ssh_alias)
            .filter(|alias| !alias.is_empty())
            .map(str::to_string),
        target: target.clone(),
        // Who reached the target, for a caller-less re-attach to resolve it again (D3).
        owner_subject: (!subject.is_empty()).then(|| subject.clone()),
        managed_codebase,
        session_role: Some(role_name.to_string()).filter(|role| !role.is_empty()),
        effort: Some(effort.trim().to_string()).filter(|effort| !effort.is_empty()),
        cursor_chat_id: conversation.recorded_chat_id().map(str::to_string),
        ..tddy_session_split::service_util::starting_session_metadata(
            session_id, project_id, kind.name,
        )
    };
    write_session_metadata_on(&**fs, &session_dir, &meta)
        .map_err(|e| Status::internal(format!("failed to write session metadata: {e}")))?;
    // Armed only once the metadata is on disk: the recorder adds its token to it.
    token_arm.arm();
    // The roster naming them is on disk now, so the clones belong to the session rather than to the
    // start that claimed them.
    seeded_clones.keep();
    // What the session tells the fleet about itself, published when its terminal is first bridged
    // into LiveKit; the stack association is the load-bearing part (D37).
    let branch = crate::hooks_and_urls::spawned_branch_of_session(
        &**fs,
        &session_dir,
        Some(selected_branch_to_work_on)
            .filter(|branch| !branch.is_empty())
            .unwrap_or(new_branch_name),
    );
    cli_manager
        .expose_terminal_to_livekit(
            session_id,
            crate::hooks_and_urls::claude_cli_participant_metadata(
                &crate::hooks_and_urls::StartingClaudeCliSession {
                    agent: &spec.id,
                    session_id,
                    model,
                    recipe: recipe_name.as_deref().unwrap_or_default(),
                    worktree_path: &worktree_path,
                    branch: &branch,
                    work_queue_parent: &work_queue_parent,
                },
            ),
        )
        .await;

    report_the_started_session(kind, os_user, session_id, worktree_path, pid)
}
