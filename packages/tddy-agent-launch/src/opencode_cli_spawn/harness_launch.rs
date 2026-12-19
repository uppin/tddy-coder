//! Launching a registered CLI harness from its spec — as the PTY child, or inside tmux
//! (`#tmux-agent` 3/3) — for a start or a resume of [`super`].

use std::path::Path;
use std::sync::Arc;
use tddy_actions::tool::TemplateParams;
use tddy_cli_sessions::cli_session_manager::{CliSessionManager, ExitHook};
use tddy_coding_agent_specs::slots::RenderedSlots;
use tddy_rpc::Status;

pub(super) use super::harness_followers::HarnessFollowers;
use super::harness_followers::{
    follow_the_hook_log, follow_the_transcript, stopping_followers_on_exit, TranscriptPlace,
};
use crate::remote_agent_launch::{launch_on_target, RemoteLaunch};
use crate::spec_launch::{
    in_a_pane_with_only_the_agent_env, launch_host_pty, plan_host_pty,
    without_the_panes_terminal_variables, HostAgent, HostPtySession,
};
use tddy_core::session_pointer::SessionPointer;

/// How a harness is run: as the PTY child, or inside tmux — and whether the launch starts the
/// session's agent or resumes it. A re-attach-only resume's tmux probe refuses a gone session
/// instead of starting the harness afresh, so the mode never relaunches the agent
/// (`#live-truth` 2/5).
#[derive(Clone, Copy)]
pub(super) struct HarnessRun {
    in_tmux: bool,
    resume: bool,
    reattach_only: bool,
}

impl HarnessRun {
    pub(super) fn start(in_tmux: bool) -> Self {
        Self {
            in_tmux,
            resume: false,
            reattach_only: false,
        }
    }

    /// A resume's run: re-attach the agent's tmux session when it lives. A re-attach-only
    /// resume refuses a gone one instead of starting the harness afresh.
    pub(super) fn resume(in_tmux: bool, reattach_only: bool) -> Self {
        Self {
            in_tmux,
            resume: true,
            reattach_only,
        }
    }
}

/// A launched harness: the pid the session records, and the tmux session it runs in (if any).
pub(super) struct LaunchedHarness {
    pub(super) pid: u32,
    pub(super) tmux_session: Option<String>,
}

/// The session a harness is launched for.
pub(super) struct HarnessSession<'a> {
    session_id: &'a str,
    worktree_path: &'a Path,
    /// The session's directory, which holds a tmux pane's environment file.
    session_dir: &'a Path,
    /// The session owner, whose `HOME` and configured `PATH` extra the child runs under.
    os_user: &'a str,
}

impl<'a> HarnessSession<'a> {
    pub(super) fn new(
        session_id: &'a str,
        worktree_path: &'a Path,
        session_dir: &'a Path,
        os_user: &'a str,
    ) -> Self {
        HarnessSession {
            session_id,
            worktree_path,
            session_dir,
            os_user,
        }
    }
}

/// What the harness's spec is launched with: its argv's parameters and rendered slots (the route's
/// arguments already in `slots.argv_extra`), the session type it is registered under, the model,
/// the environment on top of the spec's `run.env`, and `on_exit` run once the agent has exited.
pub(super) struct HarnessSpecLaunch<'a> {
    pub(super) agent: &'a HostAgent,
    pub(super) params: &'a TemplateParams,
    pub(super) slots: &'a RenderedSlots,
    pub(super) kind: &'a str,
    pub(super) model: &'a str,
    pub(super) env: Vec<(String, String)>,
    pub(super) on_exit: Option<ExitHook>,
    /// The target the agent runs on, when the session named one: the agent is launched there
    /// through the remote-shell port instead of in a PTY (or tmux) on this host.
    pub(super) remote: Option<HarnessRemote>,
    /// Where the session's followed files deliver, and the registry their followers are kept in:
    /// an agent whose spec reads its own transcript (`coding_agent.activity`) has it followed, on
    /// this host or on its target.
    pub(super) followers: HarnessFollowers,
}

/// A harness launch on a session's target (`remote_agent_launch::launch_on_target`).
pub(super) struct HarnessRemote {
    /// The shell that reaches the target, resolved from its target before anything was cut:
    /// an ssh target's transport, or a Coder workspace's with its account's credentials.
    pub(super) shell: Arc<dyn tddy_remote_shell::RemoteShell>,
    /// The session pointer placed in the worktree on the target, whose owner the launch records.
    pub(super) pointer: Option<SessionPointer>,
    /// The target's session tooling, resolved once for a one-call launch: the manifest's session
    /// files arrive as target-absolute paths. `None` on the legacy many-call path, whose placement
    /// resolved it internally.
    pub(super) target_tooling: Option<crate::slot_files_over_shell::TargetSessionTooling>,
    /// How long the agent must stay up for the launch to count as started.
    pub(super) startup_window: std::time::Duration,
    /// How long the agent may take to be started on the target.
    pub(super) start_timeout: std::time::Duration,
    /// What this target launch does: the previous many-call path — explicitly when
    /// the caller set `legacy_connect`, or because nothing is tailored for the host —
    /// or the one-call script gate once a script is cached for it.
    pub(super) launch_gate: crate::launch_manifest::TargetLaunchGate,
    /// The session's worktree script set for the one-call manifest (#host-launch 5/5):
    /// the roster's set for the session's host and repository, empty when none was
    /// cached — and then the manifest is exactly node 3's.
    pub(super) worktree_scripts: Vec<crate::launch_manifest::ManifestFile>,
    /// The session's hook token, when its agent declares hooks: its hooks append to the hook log
    /// on the target, which this launch creates and then follows. `None` starts no follower.
    pub(super) hook_token: Option<String>,
    /// Where followed hooks are delivered, and the registry the follower is kept in for the
    /// session's exit, stop and delete. `None` delivery starts no follower.
    pub(super) hook_delivery: Option<Arc<dyn crate::remote_hook_delivery::HookReportDelivery>>,
    pub(super) hook_followers: crate::remote_hook_follower::RemoteHookFollowers,
    /// Where the agent's tmux session lives when it runs in tmux on the target
    /// (`#target-reconnect` 2/3): the main's client ending is watched through it.
    pub(super) tmux_location: Option<tddy_cli_sessions::tmux_location::SharedTmuxLocation>,
}

/// A harness launch on a host with a tailored launch script: everything the legacy many-call
/// path would place on the target before the agent starts travels in one manifest — the slot
/// files (the prompt, the hooks settings, the system prompt the argv names) at the paths the
/// agent is told, the session files its argv names out of the session directory (rewritten to
/// the worktree's `.tddy/`), and the session pointer — and the script's single call places
/// them all and starts the agent.
///
/// The manifest is built from the same data the legacy path launches with: the agent's argv
/// and environment as its remote command would carry them, the worktree, the session id, and
/// the gated roster's expected and installed hashes. What has no manifest field stays the
/// script's own tailored behaviour: whether and how the agent runs under tmux (the shipped
/// examples always do), the target login's trust, and the hook log's git exclusion. The hook
/// and transcript followers attach the way the legacy path attaches them, to the log at its
/// well-known path. The launched session is recorded from what the script's result line
/// carries: its tmux session (when this launch runs in tmux) and its agent's pid.
#[allow(clippy::too_many_arguments)]
#[allow(clippy::needless_pass_by_value)]
async fn launch_through_the_host_script(
    fs: &dyn tddy_fs::Fs,
    agent: &HostAgent,
    params: &TemplateParams,
    slots: &RenderedSlots,
    env: Vec<(String, String)>,
    session_id: &str,
    worktree_path: &Path,
    session_dir: &Path,
    os_user: &str,
    remote: &HarnessRemote,
    run: HarnessRun,
    followers: HarnessFollowers,
    on_exit: Option<ExitHook>,
    expected_script_sha256: &str,
    installed_script_sha256: Option<&str>,
) -> Result<LaunchedHarness, Status> {
    use crate::launch_manifest::{
        launch_target_session, manifest_file_of_session_pointer,
        manifest_file_of_session_tools_wrapper, manifest_files_of_slot_files, FnLegacy,
        LaunchManifest, LaunchStartError,
    };

    let failed = |error: String| Status::internal(format!("session {session_id}: {error}"));
    // The launch the legacy many-call path would run, planned the same way but written
    // nowhere: the slot files are the target's to hold, so they are taken out before the
    // plan can write them on this host, exactly as `plan_the_launch` takes them.
    let mut render_slots = slots.clone();
    let slot_files = std::mem::take(&mut render_slots.files);
    // The agent is the target's own, found by its bare command on the target's login `PATH`:
    // the binary this host resolved means nothing there.
    let mut on_the_target = agent.clone();
    on_the_target.tool.binary = std::path::PathBuf::from(&agent.tool.command);
    // `on_target` lets a spec render what only a start on a target needs (Cursor's `--trust`).
    let params = params.clone().with_flag("on_target", true);
    let mut plan = crate::spec_launch::plan_host_pty(&on_the_target, &params, &render_slots)
        .map_err(|error| failed(format!("its agent cannot be planned: {error}")))?;
    let mut files = manifest_files_of_slot_files(&slot_files).map_err(failed)?;
    // A file the launch rendered into this session's directory (its appended system prompt)
    // is the target's to hold too: collected here — where the legacy path copies it onto the
    // target and rewrites the argv — so the script places it and the manifest's argv is what
    // the agent runs with there.
    files.extend(
        session_file_copies_for_manifest(
            fs,
            session_id,
            session_dir,
            worktree_path,
            &slot_files,
            &mut plan,
        )
        .await?,
    );
    // The session pointer and its wrapper travel as target-absolute session-home files: the
    // start (or resume) resolved the target's home once, and the one-call launch never makes a
    // second call to learn it. A target with no `tddy-tools` to wrap gets the pointer alone.
    if let Some(pointer) = &remote.pointer {
        let tooling = remote.target_tooling.as_ref().ok_or_else(|| {
            failed("the one-call launch resolved no target session tooling".to_string())
        })?;
        files.push(
            manifest_file_of_session_pointer(session_id, &tooling.home, pointer).map_err(failed)?,
        );
        if let Some(real) = tooling.real_tddy_tools.as_deref() {
            files.push(manifest_file_of_session_tools_wrapper(
                session_id,
                &tooling.home,
                real,
            ));
        }
    }
    // Only what the daemon passes on purpose travels: the spec's `pass_env` values and the
    // launch's own. The base set (`HOME`, `PATH`, `TMPDIR`, the target's forwarded agent
    // socket) is the target's, expanded there — exactly as the legacy remote command carries
    // them (`remote_command`).
    let mut passed = agent.spec.passed_env(std::env::vars_os());
    passed.extend(plan.env);
    passed.extend(env);
    let mut environment: std::collections::BTreeMap<String, String> = passed.into_iter().collect();
    // A hooked agent on a target reports with the tddy-tools shim: install this
    // session's copy beside it and put its directory on the agent's PATH, before the
    // manifest the agent starts from is built. Without a hook token nothing follows
    // the session, so no shim is needed.
    if let Some(token) = &remote.hook_token {
        let install =
            crate::shim_install::install_target_shim(remote.shell.as_ref(), worktree_path, token)
                .await
                .map_err(|error| {
                    failed(format!("its tddy-tools shim was not installed: {error}"))
                })?;
        let base = environment.remove("PATH").unwrap_or(install.target_path);
        environment.insert(
            "PATH".to_string(),
            crate::shim_install::shim_path_value(&install.shim_dir, &base),
        );
    }
    // The agent's `PATH` with the worktree bin first, then the host bin, then the
    // inherited path (#host-launch 5/5): a hooked launch already carries its concrete
    // shim `PATH` above, so only a launch with no shim install names it here — the
    // start script establishes the same order on the target either way.
    if !environment.contains_key("PATH") {
        environment.insert(
            "PATH".to_string(),
            crate::launch_manifest::target_agent_path(&worktree_path.to_string_lossy()),
        );
    }
    let manifest = LaunchManifest {
        session_id: session_id.to_string(),
        worktree_path: worktree_path.to_string_lossy().into_owned(),
        files,
        agent_argv: plan.argv,
        environment,
        expected_script_sha256: expected_script_sha256.to_string(),
        worktree_scripts: remote.worktree_scripts.clone(),
    };
    // The legacy path is unreachable past the gate: this arm runs only when the gate read a
    // cached script and `legacy_connect` was not set.
    let no_legacy = FnLegacy(|_: &LaunchManifest| async {
        Err(LaunchStartError::ScriptFailed(
            "the one-call launch never takes the legacy path".to_string(),
        ))
    });
    let shell = Arc::clone(&remote.shell);
    let result = launch_target_session(
        shell.as_ref(),
        &manifest,
        installed_script_sha256,
        false,
        &no_legacy,
        run.resume,
    )
    .await
    .map_err(|error| match error {
        LaunchStartError::ScriptNotReady(why) => Status::failed_precondition(why),
        error => failed(format!("its host launch script failed: {error}")),
    })?;
    let Some(pid) = result.agent_pid else {
        return Err(failed(
            "the host launch script reported no agent pid".to_string(),
        ));
    };
    // A hooked agent on a target appends to its hook log there; the script places it with the
    // manifest's files, and it is followed once the agent is up — at its well-known path, with
    // no creation call of its own.
    //
    // `on_exit` has nothing to attach to: it stops the followers and removes the pointer
    // when the launch's own client exits, and a script launch spawns no client — the agent
    // outlives the one call on the target. Cleanup belongs to the session's stop and delete
    // paths, which own the followers and the pointer from the recorded session.
    let _ = on_exit;
    let hook_log = match (&remote.hook_token, &remote.hook_delivery) {
        (Some(_), Some(_)) => Some(tddy_core::remote_hook_log_in(worktree_path)),
        _ => None,
    };
    if let Some(log) = hook_log {
        follow_the_hook_log(
            remote,
            &log,
            (session_id, session_dir),
            os_user,
            worktree_path,
            agent.spec.answer_wait_secs(),
        );
        // The transcript's `tail` lives as long as the session's hook log on the target.
        follow_the_transcript(
            fs,
            agent,
            &followers,
            TranscriptPlace::Target {
                shell: Arc::clone(&shell),
                alive_while: log,
            },
            (session_id, session_dir, os_user),
        )
        .await;
    } else if agent.spec.activity().followed_transcript().is_some() {
        log::warn!(
            "session {session_id}: its agent's transcript is not followed on the target: \
             the target session has no hook log to keep the follower alive"
        );
    }
    Ok(LaunchedHarness {
        pid,
        tmux_session: run.in_tmux.then(|| result.tmux_session.clone()),
    })
}

/// The session files a launch's argv names out of its session directory, as manifest files at
/// the target paths the legacy path copies them to (the worktree's `.tddy/`), with the plan's
/// argv rewritten to those copies. Mirrors `write_rendered_session_files`, but collects the
/// copies for the script instead of writing them through the port.
async fn session_file_copies_for_manifest(
    fs: &dyn tddy_fs::Fs,
    session_id: &str,
    session_dir: &Path,
    worktree: &Path,
    slot_files: &[(std::path::PathBuf, Vec<u8>)],
    plan: &mut crate::spec_launch::HostPtyPlan,
) -> Result<Vec<crate::launch_manifest::ManifestFile>, Status> {
    let failed = |error: String| Status::internal(format!("session {session_id}: {error}"));
    let on_the_target = worktree.join(".tddy");
    let mut copies = Vec::new();
    for argument in &mut plan.argv {
        let path = Path::new(argument.as_str());
        let Ok(relative) = path.strip_prefix(session_dir) else {
            continue;
        };
        // `metadata_follow`, as before: `is_file` follows a link.
        if !matches!(fs.metadata_follow(path), Ok(m) if m.kind == tddy_fs::FsKind::File)
            || slot_files.iter().any(|(written, _)| written == path)
        {
            continue;
        }
        let bytes = fs.read(path).map_err(|error| {
            failed(format!(
                "the session file {} cannot be read: {error}",
                path.display()
            ))
        })?;
        let contents = std::str::from_utf8(&bytes).map_err(|_| {
            failed(format!(
                "the session file {} is not UTF-8: the one-call manifest carries text only",
                path.display()
            ))
        })?;
        let target_path = on_the_target.join(relative).to_string_lossy().into_owned();
        copies.push(crate::launch_manifest::ManifestFile {
            path: target_path.clone(),
            contents: contents.to_string(),
            executable: false,
        });
        *argument = target_path;
    }
    Ok(copies)
}

/// Spawn the harness from its spec as the session's OS user — whose `HOME` and configured `PATH`
/// extra the child must run under, or its user-local binary and credentials are never found (a
/// systemd daemon's own `PATH` is minimal). In tmux (`run.in_tmux`) the spec's rendered argv runs in
/// a session of its own, re-attached on a resume when alive.
pub(super) async fn launch(
    fs: &dyn tddy_fs::Fs,
    cli_manager: &Arc<CliSessionManager>,
    session: HarnessSession<'_>,
    launch: HarnessSpecLaunch<'_>,
    run: HarnessRun,
) -> Result<LaunchedHarness, Status> {
    let HarnessSession {
        session_id,
        worktree_path,
        session_dir,
        os_user,
    } = session;
    let HarnessSpecLaunch {
        agent,
        params,
        slots,
        kind,
        model,
        mut env,
        on_exit,
        remote,
        followers,
    } = launch;
    let failed = |e: crate::spec_launch::SpecLaunchError| {
        Status::internal(format!("failed to spawn {kind}: {e}"))
    };
    if let Some(remote) = remote {
        // A host with a tailored launch script never takes the many-call path by accident:
        // the one call through its script is the only way forward, and the refusal below
        // names the explicit `legacy_connect` retry. Nothing falls back on its own.
        if let crate::launch_manifest::TargetLaunchGate::OneCall {
            expected_script_sha256,
            installed_script_sha256,
        } = &remote.launch_gate
        {
            return launch_through_the_host_script(
                fs,
                agent,
                params,
                slots,
                env,
                session_id,
                worktree_path,
                session_dir,
                os_user,
                &remote,
                run,
                followers,
                on_exit,
                expected_script_sha256,
                installed_script_sha256.as_deref(),
            )
            .await;
        }
        let shell = Arc::clone(&remote.shell);
        // A hooked agent on a target appends to its hook log there: create it before the agent
        // starts, and follow it once the agent is up.
        let hook_log = match (&remote.hook_token, &remote.hook_delivery) {
            (Some(_), Some(_)) => Some(
                crate::remote_hook_follower::create_remote_hook_log(shell.as_ref(), worktree_path)
                    .await
                    .map_err(|e| Status::internal(format!("failed to spawn {kind}: {e}")))?,
            ),
            _ => None,
        };
        // The same agent reports with the tddy-tools shim the guidance names: install this
        // session's copy beside it, on the PATH the remote command carries, before it starts.
        if let Some(token) = &remote.hook_token {
            let install =
                crate::shim_install::install_target_shim(shell.as_ref(), worktree_path, token)
                    .await
                    .map_err(|error| {
                        Status::internal(format!(
                            "failed to spawn {kind}: its tddy-tools shim was not installed: \
                             {error}"
                        ))
                    })?;
            let path = match env.iter().find(|(name, _)| name == "PATH") {
                Some((_, existing)) => {
                    crate::shim_install::shim_path_value(&install.shim_dir, existing)
                }
                None => {
                    crate::shim_install::shim_path_value(&install.shim_dir, &install.target_path)
                }
            };
            if let Some(entry) = env.iter_mut().find(|(name, _)| name == "PATH") {
                entry.1 = path;
            } else {
                env.push(("PATH".to_string(), path));
            }
        }
        // The session's exit stops its followers and removes its log, after the launch's own
        // exit work: the registry entries are registered below, once the agent is up. In tmux the
        // exit is the attached client's, and the agent may well outlive it — a dropped ssh, a
        // detach, a restarted daemon: while its tmux session lives, the followers keep reading.
        let on_exit = match hook_log.as_ref() {
            Some(_) => Some(stopping_followers_on_exit(
                on_exit,
                remote.hook_followers.clone(),
                session_id,
                run.in_tmux.then(|| Arc::clone(&shell)),
            )),
            None => on_exit,
        };
        let launched = launch_on_target(
            fs,
            agent,
            params,
            slots,
            RemoteLaunch {
                shell: Arc::clone(&shell),
                worktree: worktree_path,
                session_dir,
                pointer: remote.pointer.as_ref(),
                startup_window: remote.startup_window,
                start_timeout: remote.start_timeout,
                clone_root: crate::remote_agent_launch::clone_root_of_worktree(
                    worktree_path,
                    session_id,
                ),
                tmux: run.in_tmux,
                tmux_location: remote.tmux_location.clone(),
            },
            host_pty_session(cli_manager, session_id, os_user, kind, model, env),
            on_exit,
        )
        .await
        .map_err(|e| Status::internal(format!("failed to spawn {kind}: {e}")))?;
        if let Some(log) = hook_log {
            follow_the_hook_log(
                &remote,
                &log,
                (session_id, session_dir),
                os_user,
                worktree_path,
                agent.spec.answer_wait_secs(),
            );
            // The transcript's `tail` lives as long as the session's hook log on the target.
            follow_the_transcript(
                fs,
                agent,
                &followers,
                TranscriptPlace::Target {
                    shell: Arc::clone(&shell),
                    alive_while: log,
                },
                (session_id, session_dir, os_user),
            )
            .await;
        } else if agent.spec.activity().followed_transcript().is_some() {
            log::warn!(
                "session {session_id}: its agent's transcript is not followed on the target: \
                 the target session has no hook log to keep the follower alive"
            );
        }
        return Ok(LaunchedHarness {
            pid: launched.handle.pid,
            tmux_session: run
                .in_tmux
                .then(|| crate::remote_agent_launch::target_tmux_session_name(session_id)),
        });
    }
    if run.in_tmux {
        let plan = plan_host_pty(agent, params, slots).map_err(failed)?;
        let env: Vec<(String, String)> = plan.env.into_iter().chain(env).collect();
        let env = pane_agent_env(agent, env);
        let tmux_launch = crate::cli_harness_tmux::HarnessTmuxLaunch {
            os_user,
            session_id,
            worktree_path: worktree_path.to_path_buf(),
            session_dir: session_dir.to_path_buf(),
            kind,
            argv: in_a_pane_with_only_the_agent_env(plan.argv, &env),
            env,
            on_exit,
        };
        let launched = start_or_resume_in_tmux(cli_manager, run, tmux_launch).await?;
        // An agent in tmux on this host outlives its client: its follower is stopped with the
        // session (stop, delete), not with a terminal.
        follow_the_transcript(
            fs,
            agent,
            &followers,
            TranscriptPlace::Host,
            (session_id, session_dir, os_user),
        )
        .await;
        return Ok(LaunchedHarness {
            pid: launched.pane_pid,
            tmux_session: Some(launched.tmux_session),
        });
    }
    // A transcript follower on this host ends with the agent's PTY. It starts first, so an agent
    // that exits at once finds it registered and its exit hook stops it; the transcript need not
    // exist yet (`tail -F`).
    let follows_transcript =
        followers.delivery.is_some() && agent.spec.activity().followed_transcript().is_some();
    let on_exit = if follows_transcript {
        follow_the_transcript(
            fs,
            agent,
            &followers,
            TranscriptPlace::Host,
            (session_id, session_dir, os_user),
        )
        .await;
        Some(stopping_followers_on_exit(
            on_exit,
            followers.registry.clone(),
            session_id,
            None,
        ))
    } else {
        on_exit
    };
    let handle = match launch_host_pty(
        agent,
        params,
        slots,
        worktree_path,
        host_pty_session(cli_manager, session_id, os_user, kind, model, env),
        on_exit,
    )
    .await
    {
        Ok(handle) => handle,
        Err(error) => {
            // No agent, so no exit to stop the follower with.
            followers.registry.stop_and_remove_log(session_id).await;
            return Err(failed(error));
        }
    };
    Ok(LaunchedHarness {
        pid: handle.pid,
        tmux_session: None,
    })
}

fn host_pty_session<'a>(
    cli_manager: &'a Arc<CliSessionManager>,
    session_id: &'a str,
    os_user: &'a str,
    kind: &'a str,
    model: &'a str,
    env: Vec<(String, String)>,
) -> HostPtySession<'a> {
    HostPtySession {
        manager: cli_manager,
        session_id,
        session_type: kind,
        model,
        env,
        os_user: Some(os_user),
    }
}

fn pane_agent_env(agent: &HostAgent, env: Vec<(String, String)>) -> Vec<(String, String)> {
    without_the_panes_terminal_variables(agent.env_base.agent_env(
        &agent.spec,
        std::env::vars_os(),
        &env,
    ))
}

async fn start_or_resume_in_tmux(
    cli_manager: &Arc<CliSessionManager>,
    run: HarnessRun,
    tmux_launch: crate::cli_harness_tmux::HarnessTmuxLaunch<'_>,
) -> Result<crate::claude_cli_tmux::TmuxLaunched, Status> {
    let launched = if run.resume {
        crate::cli_harness_tmux::resume_harness_in_tmux(cli_manager, tmux_launch, run.reattach_only)
            .await?
    } else {
        crate::cli_harness_tmux::start_harness_in_tmux(cli_manager, tmux_launch).await?
    };
    Ok(launched)
}
