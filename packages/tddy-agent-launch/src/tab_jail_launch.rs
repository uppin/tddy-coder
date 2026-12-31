//! The daemon's [`TabJailSpawn`]: a jailed shell tab's jail, launched from the session's own jail
//! closure (`#session-liveness` 5/8).
//!
//! The jail is lowered as the session's main jail is ([`lower_tool_jail`] over the session agent's
//! closure, [`build_tool_jail_plan`], [`spawn_sandbox_plan`], the host relay), so it has the same
//! worktree mount, egress policy and tool relay — but its runner execs the session user's login
//! shell — the one [`TabJailLaunch::login_shell`] names, the session's OS user's — and every file it
//! writes is the tab's own ([`TabJailLaunch::paths`]). It shares the extracted pieces of
//! [`LaunchSessions::launch_jailed`] rather than growing it.
//!
//! **The grants are lowered on the session's provider route**, re-resolved from the owner's vault as
//! a resume's is ([`tab_route`]): the route's host joins the shell's egress, and a `when: unrouted`
//! item is dropped, exactly as in the main jail. The route's credentials are not given to the
//! shell: they belong to the agent.
//!
//! **A tab jail's records are the main's alone.** It writes no usage context and no capture
//! recording: the session's usage is its agent's, and its capture is its agent's terminal.
//!
//! [`lower_tool_jail`]: tddy_daemon_sandbox::tool_jail::lower_tool_jail
//! [`build_tool_jail_plan`]: tddy_daemon_sandbox::tool_jail::build_tool_jail_plan
//! [`spawn_sandbox_plan`]: tddy_daemon_sandbox::sandbox_session::spawn_sandbox_plan
//!
//! PRD: docs/ft/daemon/session-liveness.md (A sandboxed session's tabs)

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex as StdMutex};

use async_trait::async_trait;
use tddy_core::provider_route::HarnessRoute;
use tddy_daemon_sandbox::sandbox_session::{
    dial_and_bridge_with_egress, sandbox_error_to_status, spawn_sandbox_plan,
    wait_for_sandbox_ready, SandboxRunnerSpawn, SandboxSessionState, SandboxSessionStateInit,
};
use tddy_daemon_sandbox::tab_jails::{TabJailAgent, TabJailLaunch, TabJailPaths, TabJailSpawn};
use tddy_daemon_sandbox::tool_jail::{
    build_tool_jail_plan, lower_tool_jail, ToolJailGrants, ToolJailInputs,
};
use tddy_rpc::Status;
use tddy_sandbox_api::api::MountSpec;
use tddy_sandbox_runner_api::api::{EgressGuard, ExecPlan};
use tddy_task_terminal::TerminalCapture;

use crate::cli_harness_jail::{closure_defs, require_jail_route};
use crate::harness_from_spec::{cli_launcher, resolve_session_agent_for_user, CliSessionAgent};
use crate::jail_launch::{
    host_home, jail_path, needs_egress_shim, pick_egress_shim_port, runner_argv, write_exec_plan,
    RunnerArgv, JAIL_READY_TIMEOUT,
};
use crate::launch_ports::LaunchSessions;
use crate::session_acting_identity::SessionAccountAccess;
use crate::session_provider_route::resume_route;
use crate::svc_start_sandboxed_claude_cli_session::JailDirs;
use crate::tab_jail_agent::TabJailAgentPlanner;

impl LaunchSessions {
    /// What starts a tab's jail: the double a test gave the host, or this topic's own launch.
    pub fn tab_jail_spawn(&self) -> Arc<dyn TabJailSpawn> {
        match &self.tab_jail_spawn {
            Some(spawn) => Arc::clone(spawn),
            None => Arc::new(self.clone()),
        }
    }
}

#[async_trait]
impl TabJailSpawn for LaunchSessions {
    async fn spawn_shell(
        &self,
        launch: &TabJailLaunch,
    ) -> Result<Arc<SandboxSessionState>, Status> {
        let session_agent = self.session_agent_of_tab(launch).await?;
        let defs = closure_defs(session_agent.agents.registry(), &session_agent.agent)?;
        let closure: Vec<_> = session_agent
            .agent
            .deps
            .iter()
            .chain([&session_agent.agent.tool])
            .cloned()
            .collect();
        log::debug!(
            "tab {} of session {}: a jail running {} for {}",
            launch.terminal_id,
            launch.session_id,
            launch.login_shell,
            launch.os_user
        );
        let dirs = prepare_tab_dirs(&*self.fs, launch)?;
        let route = tab_route(
            &*self.fs,
            &self.host.subject_account_access(&launch.subject),
            &session_agent,
            &launch.session_dir,
        )?;
        // The session's grants, lowered as its main jail's are, on the route its main runs on.
        let mut grants = lower_tool_jail(&ToolJailInputs {
            fs: &self.fs,
            tool: &session_agent.agent.tool,
            closure: &closure,
            defs: &defs,
            tddy_home: &self.tddy_data_dir,
            host_home: &host_home()?,
            scratch_dir: &dirs.scratch_dir,
            host: session_agent.agents.host(),
            route: route.as_ref(),
            probe: self.sandbox_ports.probe.as_ref(),
        })?;
        // The session's worktree is the shell's whole point: mounted writable, as the tab's cwd.
        grants.mounts.push(MountSpec::read_write(&launch.worktree));
        let exec_plan = shell_exec_plan(launch, &grants);
        write_exec_plan(&*self.fs, &exec_plan_path_of(launch, &dirs), &exec_plan)?;
        self.run_tab_jail(launch, &dirs, grants, &closure_ids(&closure), None)
            .await
    }

    /// The jail planned by [`crate::tab_jail_agent::TabJailAgentPlanner`], spawned, waited for and
    /// bridged as the main's is (`#session-liveness` 7/8). Writes none of the session's records.
    async fn spawn_agent(
        &self,
        launch: &TabJailLaunch,
        agent: &TabJailAgent,
    ) -> Result<Arc<SandboxSessionState>, Status> {
        let tab_agent = self.tab_agent_of(agent, &launch.os_user).await?;
        let dirs = prepare_tab_dirs(&*self.fs, launch)?;
        let route = tab_route(
            &*self.fs,
            &self.host.subject_account_access(&launch.subject),
            &tab_agent,
            &launch.session_dir,
        )?;
        // The plan is written where the runner reads it: the tab's files, under the canonical root.
        let mut canonical = launch.clone();
        canonical.paths.exec_plan = exec_plan_path_of(launch, &dirs);
        canonical.paths.scratch_dir = dirs.scratch_dir.clone();
        let host_home = host_home()?;
        let planner = TabJailAgentPlanner {
            fs: &self.fs,
            coding_agents: &self.coding_agents,
            tddy_home: &self.tddy_data_dir,
            host_home: &host_home,
            sandbox_ports: &self.sandbox_ports,
        };
        let plan = planner.plan_on_route_with_resolved(
            &canonical,
            agent,
            route.as_ref(),
            &tab_agent.agent,
        )?;
        log::debug!(
            "tab {} of session {}: a jail running {} in conversation {}",
            launch.terminal_id,
            launch.session_id,
            agent.harness,
            agent.conversation_id
        );
        let tool_ids = closure_ids(
            &tab_agent
                .agent
                .deps
                .iter()
                .chain([&tab_agent.agent.tool])
                .cloned()
                .collect::<Vec<_>>(),
        );
        self.run_tab_jail(launch, &dirs, plan.grants, &tool_ids, route)
            .await
    }
}

impl LaunchSessions {
    /// The coding agent an agent tab of `agent`'s harness runs, resolved once for the tab's
    /// `os_user` (host resolution when unsupervised or the daemon's own user): its session type
    /// must be a CLI coding agent this host installed.
    async fn tab_agent_of(
        &self,
        agent: &TabJailAgent,
        os_user: &str,
    ) -> Result<CliSessionAgent, Status> {
        let kind = cli_launcher(Some(&self.coding_agents), &agent.harness)?.ok_or_else(|| {
            Status::failed_precondition(format!(
                "{:?} runs no coding agent, so a tab cannot run it in a jail",
                agent.harness
            ))
        })?;
        resolve_session_agent_for_user(&self.fs, &self.coding_agents, kind, os_user).await
    }

    /// The coding agent whose grants a tab of `launch`'s session runs on, resolved for the
    /// session's `os_user` (host resolution when unsupervised or the daemon's own user): the
    /// session must be sandboxed and run a CLI coding agent, or there are no grants to lower.
    async fn session_agent_of_tab(
        &self,
        launch: &TabJailLaunch,
    ) -> Result<CliSessionAgent, Status> {
        let metadata = tddy_core::read_session_metadata_on(&*self.fs, &launch.session_dir)
            .map_err(|error| {
                Status::internal(format!(
                    "read the record of session {}: {error}",
                    launch.session_id
                ))
            })?;
        if metadata.sandbox != Some(true) {
            return Err(Status::failed_precondition(format!(
                "session {} is not sandboxed, so it has no grants to run a tab jail with",
                launch.session_id
            )));
        }
        let session_type = metadata.session_type.as_deref().unwrap_or_default();
        let kind = cli_launcher(Some(&self.coding_agents), session_type)?.ok_or_else(|| {
            Status::failed_precondition(format!(
                "session {} runs no coding agent ({session_type:?}), so it has no tool grants \
                 to run a tab jail with",
                launch.session_id
            ))
        })?;
        resolve_session_agent_for_user(&self.fs, &self.coding_agents, kind, &launch.os_user).await
    }
}

/// The provider route the session's tab jail is lowered on: the account the session's start
/// recorded, re-resolved from the owner's vault as it stands now, as a resume re-resolves it.
/// `None` for a session on its agent's own vendor; a session whose account is gone or whose vault is
/// locked is refused, as its resume is — a shell on the vendor's egress would be a wider jail than
/// the session's own.
pub(crate) fn tab_route(
    fs: &dyn tddy_fs_contract::Fs,
    access: &SessionAccountAccess,
    session_agent: &CliSessionAgent,
    session_dir: &Path,
) -> Result<Option<HarnessRoute>, Status> {
    require_jail_route(
        session_agent.kind.name,
        &session_agent.agent.spec,
        resume_route(fs, access, (&session_agent.kind.route).into(), session_dir)?,
    )
}

fn closure_ids(closure: &[tddy_actions_tools::ResolvedTool]) -> Vec<String> {
    closure.iter().map(|tool| tool.id.clone()).collect()
}

/// The directories a tab jail's runner is given, created and resolved to their canonical paths
/// (the profile and the socket bind are evaluated against resolved paths, as the main's are).
fn prepare_tab_dirs(
    fs: &dyn tddy_fs_contract::Fs,
    launch: &TabJailLaunch,
) -> Result<JailDirs, Status> {
    let paths = &launch.paths;
    let context_dir = launch.session_dir.join("sandbox").join("context");
    for dir in [
        paths.scratch_dir.join("home"),
        paths.scratch_dir.join("tmp"),
        paths.egress_dir.clone(),
        context_dir.clone(),
    ] {
        fs.create_dir_all(&dir)
            .map_err(|e| Status::internal(format!("mkdir {}: {e}", dir.display())))?;
    }
    let canonical = |dir: &Path| fs.canonicalize(dir).unwrap_or_else(|_| dir.to_path_buf());
    let sandbox_root = canonical(&paths.root);
    let scratch_dir = sandbox_root.join(".work");
    Ok(JailDirs {
        egress_dir: canonical(&paths.egress_dir),
        scratch_tmp: scratch_dir.join("tmp"),
        scratch_dir,
        context_dir: canonical(&context_dir),
        sandbox_root,
    })
}

/// `path` of `paths`, re-rooted at the canonical `root` of `dirs`.
fn under_canonical_root(paths: &TabJailPaths, dirs: &JailDirs, path: &Path) -> PathBuf {
    match path.strip_prefix(&paths.root) {
        Ok(relative) => dirs.sandbox_root.join(relative),
        Err(_) => path.to_path_buf(),
    }
}

/// Where the tab jail's runner reads its exec plan: the tab's file under the canonical sandbox root.
fn exec_plan_path_of(launch: &TabJailLaunch, dirs: &JailDirs) -> PathBuf {
    under_canonical_root(&launch.paths, dirs, &launch.paths.exec_plan)
}

/// What the tab jail's runner execs: the login shell, with the grants' env and tool links first on
/// its `PATH`.
fn shell_exec_plan(launch: &TabJailLaunch, grants: &ToolJailGrants) -> ExecPlan {
    let mut env: BTreeMap<String, String> = grants.env.clone();
    env.insert("PATH".to_string(), jail_path(&grants.bin_dir));
    ExecPlan {
        argv: vec![launch.login_shell.clone()],
        env,
        files: Vec::new(),
        egress_shim: needs_egress_shim(&grants.egress),
    }
}

/// A tab jail's runner, planned and not yet spawned: its plan, the marker it writes when ready, and
/// the guard that holds its relayed tunnels to its egress policy.
struct PlannedTabJail {
    plan: tddy_sandbox_api::api::SandboxPlan,
    ready_marker: PathBuf,
    egress_guard: EgressGuard,
}

impl LaunchSessions {
    /// Spawn the runner of `launch` with `grants`, wait for it, bridge its terminal, and return its
    /// state — the tab jail's counterpart of the main's launch, over the tab's own files. The
    /// runner execs the plan already written at [`exec_plan_path_of`]; `route` is the agent's
    /// provider route, handed to the runner (a shell is given none).
    async fn run_tab_jail(
        &self,
        launch: &TabJailLaunch,
        dirs: &JailDirs,
        grants: ToolJailGrants,
        tool_ids: &[String],
        route: Option<HarnessRoute>,
    ) -> Result<Arc<SandboxSessionState>, Status> {
        let PlannedTabJail {
            plan,
            ready_marker,
            egress_guard,
        } = self.plan_tab_jail(launch, dirs, grants, tool_ids, route)?;
        let mut handle =
            spawn_sandbox_plan(self.fs.clone(), plan, &self.sandbox_ports).map_err(|e| {
                let mut status = sandbox_error_to_status(e);
                status.message = format!("{}\n{}", status.message, egress_logs(&*self.fs, dirs));
                status
            })?;
        wait_for_sandbox_ready(
            &*self.fs,
            &mut handle,
            &ready_marker,
            JAIL_READY_TIMEOUT,
            &dirs.egress_dir,
        )
        .await
        .map_err(|e| {
            let logs = egress_logs(&*self.fs, dirs);
            Status::deadline_exceeded(format!("wait for the tab jail to be ready: {e}\n{logs}"))
        })?;
        self.bridge_tab_terminal(launch, dirs, handle, ready_marker, egress_guard)
            .await
    }

    /// Plan the runner over the tab's own files, which hold its exec plan already: socket, marker, plan
    /// and profile re-rooted under the canonical sandbox root, no stale socket or marker of an earlier
    /// jail of this tab left to be read as this one's.
    fn plan_tab_jail(
        &self,
        launch: &TabJailLaunch,
        dirs: &JailDirs,
        grants: ToolJailGrants,
        tool_ids: &[String],
        route: Option<HarnessRoute>,
    ) -> Result<PlannedTabJail, Status> {
        let paths = &launch.paths;
        let session_id = launch.session_id.as_str();
        let ready_marker = under_canonical_root(paths, dirs, &paths.ready_marker);
        let exec_plan_path = exec_plan_path_of(launch, dirs);
        let shim_port = pick_egress_shim_port(&grants.egress)?;
        let egress_guard = EgressGuard::new(grants.egress.clone(), session_id, tool_ids.to_vec());
        let _ = self.fs.remove_file(&paths.ipc_socket);
        let _ = self.fs.remove_file(&ready_marker);
        let mut runner_argv = runner_argv(
            &*self.fs,
            RunnerArgv {
                session_id,
                dirs,
                ipc_socket: &paths.ipc_socket,
                ready_marker: &ready_marker,
                exec_plan: &exec_plan_path,
                shim_port,
                egress: &grants.egress,
                tool_ids,
            },
        );
        runner_argv.extend([
            "--cwd".to_string(),
            launch.worktree.to_string_lossy().into_owned(),
        ]);
        let spawn = self.tab_runner_spawn(launch, dirs, runner_argv, &grants, shim_port, route);
        let plan = build_tool_jail_plan(&*self.fs, &self.sandbox_ports, spawn, grants)
            .map_err(sandbox_error_to_status)?;
        Ok(PlannedTabJail {
            plan,
            ready_marker,
            egress_guard,
        })
    }

    /// The runner spawn of a tab's jail: the tab's own socket, profile and scratch, the grants' mounts,
    /// and the host's cgroup delegation.
    fn tab_runner_spawn(
        &self,
        launch: &TabJailLaunch,
        dirs: &JailDirs,
        runner_argv: Vec<String>,
        grants: &ToolJailGrants,
        shim_port: Option<u16>,
        route: Option<HarnessRoute>,
    ) -> SandboxRunnerSpawn {
        let paths = &launch.paths;
        SandboxRunnerSpawn {
            project_root: dirs.sandbox_root.clone(),
            scratch_dir: dirs.scratch_dir.clone(),
            egress_dir: dirs.egress_dir.clone(),
            profile_path: under_canonical_root(paths, dirs, &paths.profile),
            runner_argv,
            env: tddy_sandbox_rules::scratch_runner_env(
                &dirs.scratch_dir.join("home"),
                &dirs.scratch_tmp,
                &launch.session_id,
                &paths.ipc_socket,
                &dirs.egress_dir,
            ),
            loopback_allow_ports: shim_port.into_iter().collect(),
            ipc_socket: Some(paths.ipc_socket.clone()),
            mounts: grants.mounts.clone(),
            host_home: None,
            cgroup: tddy_daemon_kernel::config::sandbox_cgroup_config(&self.config),
            // The route's env and credentials are the agent's: a shell's jail is lowered on the
            // route's egress ([`tab_route`]) and is given none of them.
            route,
            context_dir: Some(dirs.context_dir.clone()),
            stdio: true,
        }
    }

    /// Dial the ready runner's `SessionChannel`, bridge its terminal and relay, and return the tab
    /// jail's state: its capture is the tab's own, and nothing of it is recorded.
    async fn bridge_tab_terminal(
        &self,
        launch: &TabJailLaunch,
        dirs: &JailDirs,
        mut handle: tddy_sandbox_api::api::SandboxHandle,
        ready_marker: PathBuf,
        egress_guard: EgressGuard,
    ) -> Result<Arc<SandboxSessionState>, Status> {
        let session_id = launch.session_id.as_str();
        let (stdout_tx, _) = tokio::sync::broadcast::channel(256);
        let capture = Arc::new(StdMutex::new(TerminalCapture::new()));
        let (stdin_tx, stdin_rx) = tokio::sync::mpsc::unbounded_channel();
        let bridge = dial_and_bridge_with_egress(
            session_id,
            launch.worktree.clone(),
            Arc::new(tddy_subagent_worktree::GitConversationCalls::new(
                self.git_program()?,
                self.fs.clone(),
            )),
            self.fs.clone(),
            &mut handle,
            self.task_registry.clone(),
            stdout_tx.clone(),
            Arc::clone(&capture),
            stdin_rx,
            Arc::new(Vec::new()),
            launch.session_dir.clone(),
            self.agent_activity_hub.clone(),
            self.host
                .sandbox_rpc_handler(session_id, &launch.session_dir),
            egress_guard,
        )
        .await
        .map_err(|e| {
            let logs = egress_logs(&*self.fs, dirs);
            Status::internal(format!("dial the tab jail's SessionChannel: {e}\n{logs}"))
        })?;
        let pid = handle.pid();
        Ok(Arc::new(
            SandboxSessionState::new(SandboxSessionStateInit {
                pid,
                worktree_path: launch.worktree.clone(),
                stdout_tx,
                capture,
                stdin_tx,
                ready_marker,
                handle,
                managed_workflow: None,
            })
            .with_bridge(bridge),
        ))
    }
}

/// The tab jail's egress log, for an error naming why its runner did not come up.
fn egress_logs(fs: &dyn tddy_fs_contract::Fs, dirs: &JailDirs) -> String {
    tddy_sandbox_rules::format_egress_logs_on(fs, &dirs.egress_dir)
}
