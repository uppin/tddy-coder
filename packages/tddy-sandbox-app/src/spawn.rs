//! Spawn `tddy-sandbox-runner` inside Seatbelt without a host `tddy-daemon`.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use tddy_actions::tool::ProcessToolHost;
use tddy_coding_agent_specs::claude_tools::effective_replaced_tools;
use tddy_daemon_sandbox::sandbox_session::{
    copy_dir_all, pick_free_loopback_port, resolve_sandbox_runner_path, resolve_tddy_tools_path,
    spawn_sandbox_plan, wait_for_sandbox_ready, SandboxRunnerSpawn,
};
use tddy_daemon_sandbox::tool_jail::{build_tool_jail_plan, lower_tool_jail, ToolJailInputs};
use tddy_sandbox::SandboxContextDir;
use tddy_sandbox_api::api::{SandboxHandle, SubagentReplacement};

/// The sandbox host-effect ports this app wires: the one implementation, as the daemon wires it.
pub(crate) fn sandbox_ports() -> tddy_sandbox_api::api::SandboxPorts {
    std::sync::Arc::new(tddy_sandbox::SandboxEffects).ports()
}

/// The canonical per-user temp dir, through the filesystem port — the lookup
/// [`tddy_sandbox_api::api::SandboxSpec::short_ipc_socket_path`] is answered with.
fn canonical_temp_dir(fs: &dyn tddy_fs_contract::Fs) -> std::path::PathBuf {
    fs.canonicalize(&std::env::temp_dir())
        .unwrap_or_else(|_| std::env::temp_dir())
}
use tddy_sandbox_rules::{
    append_line_on, format_egress_logs_on, format_sandbox_diagnostics_on, process_jail_env,
    scratch_runner_env,
};
use tddy_sandbox_runner::api::ExecPlan;

use crate::agent_spec::{agent_exec_plan_with, AgentJail, AgentSession, ChosenAgent};
use crate::codebase_mode::CodebaseMode;

pub(crate) fn spawn_trace(session_dir: &Path, message: &str) {
    eprintln!("{message}");
    let trace = session_dir.join("spawn.trace.log");
    let _ = append_line_on(&tddy_fs::DiskFs, &trace, message);
}

/// [`spawn_trace`] without the copy to stderr: the same session trace file, for the things a
/// session has to say *after* it stops owning the terminal.
///
/// Every other trace here runs before the agent starts, when stderr is still this process's to
/// write on. A `sandboxed` session then hands the real controlling terminal to `claude`, which
/// draws its own UI on it — so a line written from a background task lands in the middle of
/// someone else's rendering, and there is no reason for the operator reading it later to be the
/// same person watching the screen now. The file is where the session's own record belongs;
/// `tail -f <session-dir>/spawn.trace.log` reads it without touching the agent's canvas.
pub(crate) fn spawn_trace_quietly(session_dir: &Path, message: &str) {
    let trace = session_dir.join("spawn.trace.log");
    let _ = append_line_on(&tddy_fs::DiskFs, &trace, message);
}

/// Parameters for a local sandboxed agent session: the agent `--agent` chose, and the jail laid out
/// around it.
pub struct SpawnParams {
    /// The agent the jail runs, resolved from the registry ([`crate::agent_spec::choose_agent`]).
    pub agent: ChosenAgent,
    /// `<tddyhome>`: where the agent's persistent home lives (`<tddyhome>/homes/<key>`).
    pub tddy_home: PathBuf,
    pub repo: PathBuf,
    pub session_id: String,
    pub model: String,
    pub permission_mode: String,
    pub tddy_tools_path: Option<String>,
    pub sandbox_runner_path: Option<String>,
    pub session_dir: PathBuf,
    /// Working directory for the agent inside the jail. Defaults to the mounted repo root.
    pub cwd: Option<PathBuf>,
    /// Where the checkout lives relative to the jail, and which side of it the agent is on.
    pub codebase_mode: CodebaseMode,
    /// Already-resolved specialized-agent defs to wire into the in-jail `tddy-tools --mcp` process
    /// (see `crate::config::resolve_session_agents`). Empty means no subagent is wired.
    pub specialized_defs: Vec<tddy_discovery::agent_def::SpecializedAgentDef>,
    /// Extra args forwarded verbatim to the in-jail agent, ahead of its slot flags.
    pub agent_args: Vec<String>,
    /// `RUST_LOG` for the in-jail `tddy-tools --mcp` server; `None` lets the app pick its default.
    pub mcp_log_level: Option<String>,
}

/// Build the (name, replaced-tools) pairs for a session's resolved specialized-agent defs — each
/// its own name + its own YAML-declared `replaces`, normalized.
pub(crate) fn specialized_agent_replacement_pairs(
    defs: &[tddy_discovery::agent_def::SpecializedAgentDef],
) -> Vec<(String, Vec<String>)> {
    defs.iter()
        .map(|def| {
            (
                def.name.clone(),
                tddy_discovery::subagent::normalize_replaced_tools(&def.replaces),
            )
        })
        .collect()
}

/// Builds the `TDDY_SUBAGENT`/`TDDY_SUBAGENTS_JSON`/(single-agent) `TDDY_SUBAGENT_REPLACES` env
/// overlay for the `tddy-tools --mcp` process that serves the session, from already-resolved
/// specialized-agent defs, plus the `TDDY_SUBAGENT_ROSTER_STATIC` declaration below. Empty when no
/// agent is configured.
///
/// Which process that is depends on the placement and on nothing else: the jail's, in the modes
/// that put the agent inside it, and the host one this app configures for `sandboxed`
/// (`crate::host_agent::host_mcp_env`). `tddy_tools::session_agents::subagents_from_env` reads the same
/// variables either way.
pub(crate) fn subagent_env_overlay(
    defs: &[tddy_discovery::agent_def::SpecializedAgentDef],
) -> std::collections::BTreeMap<String, String> {
    let mut env = std::collections::BTreeMap::new();
    if defs.is_empty() {
        return env;
    }
    let names = defs
        .iter()
        .map(|d| d.name.as_str())
        .collect::<Vec<_>>()
        .join(",");
    env.insert("TDDY_SUBAGENT".to_string(), names);
    if let Ok(defs_json) = serde_json::to_string(defs) {
        env.insert("TDDY_SUBAGENTS_JSON".to_string(), defs_json);
    }
    // Tell the MCP server that this seed is the session's whole roster, permanently
    // (`tddy_tools::session_agents::STATIC_ROSTER_ENV`). Without it the server subscribes to
    // `StreamSessionAgents` — it always sees a session-tool transport, since `TDDY_SANDBOX_TOOL_IPC`
    // is how tool calls are dispatched — and no standalone-app session serves that RPC, so a few
    // seconds in the roster reads as unreachable and every `subagent_*` call is refused.
    //
    // Unconditional across `mounted`, `managed` and `sandboxed` because the reason is the same in
    // all three: `config::resolve_session_agents` resolves the roster once, before the session
    // starts, and this app has no attach or detach to change it with. An agent here is reached
    // directly over its def's `base_url` anyway, so there is nothing a roster RPC would add.
    env.insert("TDDY_SUBAGENT_ROSTER_STATIC".to_string(), "1".to_string());
    if defs.len() == 1 {
        let (_, replaced) = &specialized_agent_replacement_pairs(defs)[0];
        if !replaced.is_empty() {
            env.insert("TDDY_SUBAGENT_REPLACES".to_string(), replaced.join(","));
        }
    }
    env
}

/// Resolve Claude's working directory inside the jail: the explicit `cwd` override if given,
/// else `context_dir` in remote-codebase mode (the repo isn't mounted there) or `repo` otherwise
/// (the repo is mounted read-write and Claude works on the real project tree).
pub(crate) fn resolve_jail_cwd(
    cwd: Option<&Path>,
    remote_codebase: bool,
    repo: &Path,
    context_dir: &Path,
) -> PathBuf {
    cwd.map(Path::to_path_buf).unwrap_or_else(|| {
        if remote_codebase {
            context_dir.to_path_buf()
        } else {
            repo.to_path_buf()
        }
    })
}

/// Build the list of read-write mounts passed to `spawn_sandbox_runner`.
///
/// `Managed` is the one mode that leaves the checkout outside: the agent reaches it only via
/// `mcp__tddy-tools__*` calls the host relays, so mounting it would hand back the direct route the
/// mode exists to remove. `Mounted` and `Sandboxed` both mount it read-write for opposite reasons
/// — in `Mounted` the agent is in the jail and needs the tree it works on, in `Sandboxed` the tree
/// is what the jail is *for*.
pub(crate) fn build_sandbox_mounts(
    mode: CodebaseMode,
    repo: &Path,
    scratch_home: &Path,
) -> Vec<tddy_sandbox_api::api::MountSpec> {
    let mut mounts = Vec::new();
    if mode != CodebaseMode::Managed {
        mounts.push(tddy_sandbox_api::api::MountSpec::read_write(repo));
    }
    mounts.push(tddy_sandbox_api::api::MountSpec::read_write(scratch_home));
    mounts
}

/// What a `--workspace-tools` jail is spawned with: the no-agent runner form a `sandboxed` session
/// uses, where the jail serves the host's tool calls against the mounted checkout instead of
/// hosting an agent of its own.
pub(crate) struct WorkspaceToolsRunnerArgs {
    pub sandbox_runner_path: String,
    pub session_id: String,
    /// The checkout, mounted read-write at this same path inside the jail.
    pub repo: PathBuf,
    pub context_dir: PathBuf,
    pub tool_ipc_socket: PathBuf,
    pub tddy_tools_path: String,
    pub ready_marker: PathBuf,
    pub grpc_socket: PathBuf,
    /// The app attaches over its existing loopback-gRPC transport, not over `--stdio`.
    pub grpc_listen_port: u16,
    /// A jail that runs the build needs the CONNECT relay the agent used to use from the other
    /// side of it.
    pub egress_shim_port: u16,
}

/// Build the argv for the no-agent jail a `sandboxed` session spawns.
///
/// Deliberately not a branch inside the agent-hosting argv builder: the two share no flag that
/// matters. There is no model, no permission mode, no agent binary and no pass-through agent args,
/// because there is no agent in this jail to give them to.
pub(crate) fn build_workspace_tools_runner_argv(args: WorkspaceToolsRunnerArgs) -> Vec<String> {
    let WorkspaceToolsRunnerArgs {
        sandbox_runner_path,
        session_id,
        repo,
        context_dir,
        tool_ipc_socket,
        tddy_tools_path,
        ready_marker,
        grpc_socket,
        grpc_listen_port,
        egress_shim_port,
    } = args;

    vec![
        sandbox_runner_path,
        "--session-id".into(),
        session_id,
        "--context-dir".into(),
        context_dir.to_string_lossy().into_owned(),
        "--tool-ipc-socket".into(),
        tool_ipc_socket.to_string_lossy().into_owned(),
        "--tddy-tools-path".into(),
        tddy_tools_path,
        "--ready-marker".into(),
        ready_marker.to_string_lossy().into_owned(),
        "--grpc-socket".into(),
        grpc_socket.to_string_lossy().into_owned(),
        // What makes this the no-agent form: the runner serves the host's `in_jail_tool_request`s
        // against the checkout as mounted here, and spawns no PTY and no in-jail MCP server.
        "--workspace-tools".into(),
        repo.to_string_lossy().into_owned(),
        // The app attaches over loopback gRPC, the transport it already drives every other session
        // with — the daemon's `--stdio` flavour of this same jail has no place here, because the
        // app does not own this process's stdio: the host agent does.
        "--grpc-listen-port".into(),
        grpc_listen_port.to_string(),
        // A jail that runs `cargo build` needs the network the daemon's workspace jail never did,
        // and reaches it through the CONNECT tunnels the host relay fulfills.
        "--egress-shim-port".into(),
        egress_shim_port.to_string(),
    ]
}

/// A sandboxed Claude or Cursor session ready for host `SessionChannel` attach.
pub struct SpawnedSandbox {
    pub handle: SandboxHandle,
    pub session_id: String,
    pub worktree_path: PathBuf,
    pub ready_marker: PathBuf,
    pub egress_dir: PathBuf,
    pub session_dir: PathBuf,
    /// The agent's `$HOME` in the jail: where its own history and credentials live.
    pub home: PathBuf,
}

pub(crate) fn canonicalize_exec_path(path: &str) -> String {
    if path.contains('/') {
        crate::app_fs()
            .canonicalize(std::path::Path::new(path))
            .map(|c| c.to_string_lossy().into_owned())
            .unwrap_or_else(|_| path.to_string())
    } else {
        path.to_string()
    }
}

async fn wait_for_runner_failure_or_settle(egress_dir: &Path) -> Result<()> {
    use tddy_sandbox_api::api::SANDBOX_RUNNER_FAILURE;

    let failure_marker = egress_dir.join(SANDBOX_RUNNER_FAILURE);
    let deadline = tokio::time::Instant::now() + std::time::Duration::from_secs(5);
    while tokio::time::Instant::now() < deadline {
        if failure_marker.exists() {
            let message = crate::app_fs()
                .read_to_string(&failure_marker)
                .unwrap_or_default();
            let logs = format_egress_logs_on(&tddy_fs::DiskFs, egress_dir);
            anyhow::bail!(
                "sandbox runner failed to start claude inside the jail.\n{message}\n{logs}"
            );
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    Ok(())
}

/// The file the runner reads its [`ExecPlan`] from, under the jail's root.
const EXEC_PLAN_FILE: &str = "exec-plan.json";

/// Default `RUST_LOG` for the in-jail `tddy-tools --mcp` server when none is named: captures
/// specialized-subagent turns and HTTP activity so failures land in the persisted log.
const DEFAULT_MCP_RUST_LOG: &str = "info,tddy_tools=debug,tddy_discovery=debug";

/// Prepare sandbox dirs, context, and spawn `sandbox-exec` → `tddy-sandbox-runner --exec-plan`.
///
/// The agent is launched the way the daemon launches one: its argv and slots rendered from its
/// spec ([`agent_exec_plan_for_jail`]), its home, files, secrets, policy and egress lowered from
/// its tool definition ([`lower_tool_jail`]), and the runner told to exec the plan. Nothing here
/// names an agent.
#[cfg(target_os = "macos")]
pub async fn spawn_claude_sandbox(params: SpawnParams) -> Result<SpawnedSandbox> {
    let repo = params
        .repo
        .canonicalize()
        .with_context(|| format!("canonicalize repo {}", params.repo.display()))?;
    if !repo.is_dir() {
        anyhow::bail!("repo is not a directory: {}", repo.display());
    }

    let session_dir = params.session_dir.clone();
    crate::app_fs()
        .create_dir_all(&session_dir)
        .context("create session dir")?;

    let sandbox_root = session_dir.join("sandbox");
    let egress_dir = session_dir.join("egress");
    crate::app_fs()
        .create_dir_all(&sandbox_root.join(".work").join("tmp"))
        .context("mkdir sandbox scratch tmp")?;
    crate::app_fs()
        .create_dir_all(&sandbox_root.join("context"))
        .context("mkdir sandbox context")?;
    crate::app_fs()
        .create_dir_all(&egress_dir)
        .context("mkdir sandbox egress")?;

    let sandbox_root = crate::app_fs()
        .canonicalize(&sandbox_root)
        .unwrap_or(sandbox_root);
    let egress_dir = crate::app_fs()
        .canonicalize(&egress_dir)
        .unwrap_or(egress_dir);
    let scratch_dir = sandbox_root.join(".work");
    let scratch_tmp = scratch_dir.join("tmp");
    let context_dir = sandbox_root.join("context");

    spawn_trace(
        &session_dir,
        &format!("preparing context from {} …", repo.display()),
    );
    let repo_for_context = repo.clone();
    // The jail's cwd carries what *this* agent reads for guidance and nothing else: the globs are
    // the agent's own spec's.
    let context_globs: Vec<String> = params.agent.spec.agent.context_globs.clone();
    let guidance_files: Vec<std::path::PathBuf> =
        params.agent.spec.agent.instructions.files.clone();
    let specialized_defs = params.specialized_defs;
    let replacement_pairs = specialized_agent_replacement_pairs(&specialized_defs);
    let git = tddy_git_exec::resolved_git_program()?;
    let ctx: SandboxContextDir = tokio::task::spawn_blocking(move || {
        let replacement_refs: Vec<Vec<&str>> = replacement_pairs
            .iter()
            .map(|(_, tools)| tools.iter().map(String::as_str).collect())
            .collect();
        let replacements: Vec<SubagentReplacement<'_>> = replacement_pairs
            .iter()
            .zip(replacement_refs.iter())
            .map(|((name, _), refs)| SubagentReplacement {
                name,
                replaced: refs,
            })
            .collect();
        let globs: Vec<&str> = context_globs.iter().map(String::as_str).collect();
        SandboxContextDir::create_with_subagent_on(
            &git,
            &tddy_fs::DiskFs,
            &repo_for_context,
            &replacements,
            &globs,
            &guidance_files,
        )
    })
    .await
    .context("context prep task join")??;
    spawn_trace(&session_dir, "copying context into jail tree …");
    let ports = sandbox_ports();
    copy_dir_all(
        &tddy_fs::DiskFs,
        ctx.path(),
        &context_dir,
        ports.context_dirs.as_ref(),
    )
    .map_err(|e| anyhow::anyhow!(e))?;
    spawn_trace(&session_dir, "context ready");

    spawn_trace(
        &session_dir,
        "resolving agent / tddy-tools / sandbox-runner paths …",
    );
    let tddy_tools_path =
        canonicalize_exec_path(&resolve_tddy_tools_path(params.tddy_tools_path.as_deref()));
    let sandbox_runner_path = params
        .sandbox_runner_path
        .clone()
        .map(|p| canonicalize_exec_path(&p))
        .unwrap_or_else(|| canonicalize_exec_path(&resolve_sandbox_runner_path()));

    // The one `tddy-tools` the jail holds is the one the agent's MCP registration runs.
    let mut agent: ChosenAgent = params.agent;
    for dep in agent
        .deps
        .iter_mut()
        .filter(|dep| dep.id == crate::agent_spec::TOOL_SERVER_DEP)
    {
        dep.binary = PathBuf::from(&tddy_tools_path);
    }
    let closure: Vec<_> = agent.deps.iter().chain([&agent.tool]).cloned().collect();
    let host_home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .filter(|home| home.is_absolute())
        .context("HOME is not set to an absolute path: a jailed tool's files are seeded from it")?;
    // The persistent home, its seeded and mirrored files, the secrets, the policy and the egress
    // the agent's definition declares.
    let grants = lower_tool_jail(&ToolJailInputs {
        fs: &(std::sync::Arc::new(tddy_fs::DiskFs) as std::sync::Arc<dyn tddy_fs::Fs>),
        tool: &agent.tool,
        closure: &closure,
        defs: &agent.defs,
        tddy_home: &params.tddy_home,
        host_home: &host_home,
        scratch_dir: &scratch_dir,
        host: &ProcessToolHost::new(std::sync::Arc::new(tddy_fs::DiskFs)),
        route: None,
        probe: ports.probe.as_ref(),
    })
    .map_err(|status| anyhow::anyhow!("lower the jail of {}: {}", agent.id, status.message))?;

    let grpc_socket = sandbox_root.join("sandbox.grpc.sock");
    let tool_ipc_socket = tddy_sandbox_api::api::SandboxSpec::short_ipc_socket_path(
        || canonical_temp_dir(&tddy_fs::DiskFs),
        &params.session_id,
    );
    let ready_marker = sandbox_root.join("sandbox.ready");
    let profile_path = sandbox_root.join("sandbox.sb");

    let grpc_listen_port =
        pick_free_loopback_port().map_err(|e| anyhow::anyhow!("pick grpc listen port: {e}"))?;
    let egress_shim_port =
        pick_free_loopback_port().map_err(|e| anyhow::anyhow!("pick egress shim port: {e}"))?;
    let loopback_allow_ports = vec![grpc_listen_port, egress_shim_port];

    // Mount the repo into the jail (read-write) and start the agent there, so it works on the real
    // project tree instead of the (guidance-only) context dir — unless the codebase is managed, in
    // which case the repo is never mounted and the agent starts in the read-only context dir,
    // reaching the real repo only via `mcp__tddy-tools__*` calls relayed by the host.
    let jail_cwd = resolve_jail_cwd(
        params.cwd.as_deref(),
        params.codebase_mode == CodebaseMode::Managed,
        &repo,
        &context_dir,
    );

    // Read the host's own controlling terminal size now, before `bridge::run_terminal_bridge`
    // hands stdin over to the jail — so the jail's PTY opens at the right size from the very
    // first frame instead of starting at a hardcoded default and waiting on a live resize (which
    // never fires if the user's terminal never actually changes size after attach) to correct it.
    let (initial_rows, initial_cols) = crate::bridge::terminal_size_or_default();

    let exec_plan = agent_exec_plan_for_jail(
        &agent,
        &AgentJail {
            session_id: params.session_id.clone(),
            model: Some(params.model.clone()),
            permission_mode: params.permission_mode.clone(),
            agent_args: params.agent_args.clone(),
            home: grants.home.clone(),
            tmp: scratch_tmp.clone(),
            context_dir: context_dir.clone(),
            cwd: jail_cwd.clone(),
            tddy_tools_path: PathBuf::from(&tddy_tools_path),
            tool_ipc_socket: tool_ipc_socket.clone(),
        },
        &egress_dir,
        params.mcp_log_level.as_deref(),
        &specialized_defs,
        &grants,
    )?;
    let exec_plan_path = sandbox_root.join(EXEC_PLAN_FILE);
    let plan_json = serde_json::to_vec_pretty(&exec_plan).context("serialize the exec plan")?;
    tddy_fs::write_atomic(&exec_plan_path, plan_json)
        .with_context(|| format!("write the exec plan {}", exec_plan_path.display()))?;

    let runner_argv = vec![
        sandbox_runner_path,
        "--session-id".into(),
        params.session_id.clone(),
        "--context-dir".into(),
        context_dir.to_string_lossy().to_string(),
        "--cwd".into(),
        jail_cwd.to_string_lossy().to_string(),
        "--grpc-socket".into(),
        grpc_socket.to_string_lossy().to_string(),
        "--tool-ipc-socket".into(),
        tool_ipc_socket.to_string_lossy().to_string(),
        "--tddy-tools-path".into(),
        tddy_tools_path,
        "--ready-marker".into(),
        ready_marker.to_string_lossy().to_string(),
        "--grpc-listen-port".into(),
        grpc_listen_port.to_string(),
        "--egress-shim-port".into(),
        egress_shim_port.to_string(),
        "--initial-cols".into(),
        initial_cols.to_string(),
        "--initial-rows".into(),
        initial_rows.to_string(),
        "--exec-plan".into(),
        exec_plan_path.to_string_lossy().to_string(),
    ];

    let mut env = scratch_runner_env(
        &grants.home,
        &scratch_tmp,
        &params.session_id,
        &tool_ipc_socket,
        &egress_dir,
    );
    env.extend(subagent_env_overlay(&specialized_defs));

    // Expose the language-agnostic `Lsp*` MCP tools in the jail only when a language server is
    // available for this repo on the host.
    if tddy_core::toolcall::lsp::lsp_executor()
        .map(|ex| ex.is_available(&params.repo))
        .unwrap_or(false)
    {
        env.insert("TDDY_LSP_TOOLS".to_string(), "rust".to_string());
    }

    // Claim the session-action surface for the in-jail MCP server: `bridge::AppToolHandler` is the
    // one host handler that answers `EstablishAction`/`ListActions`/`InvokeAction` (see
    // `crate::host_actions`), and this is the spawn path that ends in it. Deliberately not set for
    // the sandboxed-codebase session (`crate::sandboxed_session`), whose host tool IPC forwards
    // every call *into* the jail's exec-tool engine, which implements none of the three.
    env.insert(
        tddy_core::session_actions::SESSION_ACTION_TOOLS_ENV.to_string(),
        "1".to_string(),
    );

    spawn_trace(
        &session_dir,
        "spawning sandbox-exec → tddy-sandbox-runner …",
    );

    let mut mounts = build_sandbox_mounts_for(params.codebase_mode, &repo);
    mounts.extend(grants.mounts.clone());
    let spawn = SandboxRunnerSpawn {
        project_root: sandbox_root.clone(),
        scratch_dir: scratch_dir.clone(),
        egress_dir: egress_dir.clone(),
        profile_path,
        runner_argv,
        env,
        loopback_allow_ports,
        ipc_socket: Some(tool_ipc_socket),
        mounts,
        // The home is seeded by the agent's definition, not copied per session.
        host_home: None,
        // Standalone app path has no daemon config; empty config lets the cgroups backend derive
        // the delegated base at runtime (ignored by the macOS/QEMU backends).
        cgroup: tddy_sandbox_api::api::CgroupConfig::default(),
        route: None,
        context_dir: Some(context_dir.clone()),
        stdio: false,
    };
    let home = grants.home.clone();
    let plan = build_tool_jail_plan(&tddy_fs::DiskFs, &ports, spawn, grants)
        .map_err(|e| anyhow::anyhow!("build the jail's sandbox plan: {e}"))?;
    let mut handle = spawn_sandbox_plan(std::sync::Arc::new(tddy_fs::DiskFs), plan, &ports)
        .map_err(|e| {
            let logs = format_egress_logs_on(&tddy_fs::DiskFs, &egress_dir);
            anyhow::anyhow!("spawn sandbox-runner: {e}\n{logs}")
        })?;

    spawn_trace(
        &session_dir,
        &format!(
            "waiting for sandbox ready marker (timeout 120s): {}",
            ready_marker.display()
        ),
    );

    tokio::select! {
        res = wait_for_sandbox_ready(
            &tddy_fs::DiskFs,
            &mut handle,
            &ready_marker,
            std::time::Duration::from_secs(120),
            &egress_dir,
        ) => res,
        _ = tokio::signal::ctrl_c() => {
            spawn_trace(&session_dir, "interrupted (Ctrl-C) while waiting for sandbox ready");
            let _ = handle.child_mut().kill();
            let _ = handle.child_mut().wait();
            Err("interrupted waiting for sandbox ready".to_string())
        }
    }
    .map_err(|e| {
        let logs = format_egress_logs_on(&tddy_fs::DiskFs, &egress_dir);
        anyhow::anyhow!("{e}\n{logs}")
    })?;

    wait_for_runner_failure_or_settle(&egress_dir).await?;

    log::info!(
        target: "tddy_sandbox_app::spawn",
        "sandbox ready session_id={} repo={} egress={}",
        params.session_id,
        repo.display(),
        egress_dir.display()
    );
    spawn_trace(
        &session_dir,
        "sandbox ready — attaching terminal (blank screen until the agent starts is normal)",
    );

    Ok(SpawnedSandbox {
        handle,
        session_id: params.session_id,
        worktree_path: repo,
        ready_marker,
        egress_dir,
        session_dir,
        home,
    })
}

/// The read-write mounts of a jail beyond its home: the repo, unless the codebase is managed.
///
/// `Managed` is the one mode that leaves the checkout outside: the agent reaches it only via
/// `mcp__tddy-tools__*` calls the host relays, so mounting it would hand back the direct route the
/// mode exists to remove.
fn build_sandbox_mounts_for(
    mode: CodebaseMode,
    repo: &Path,
) -> Vec<tddy_sandbox_api::api::MountSpec> {
    match mode {
        CodebaseMode::Managed => Vec::new(),
        CodebaseMode::Mounted | CodebaseMode::Sandboxed => {
            vec![tddy_sandbox_api::api::MountSpec::read_write(repo)]
        }
    }
}

/// The [`ExecPlan`] the runner execs for `agent` in `jail`, with the env the agent's definition and
/// the session add on top of its spec's: the plan's own env, the home's overlay, the jail's `PATH`
/// and the log settings of the agent's `tddy-tools --mcp` server.
fn agent_exec_plan_for_jail(
    agent: &ChosenAgent,
    jail: &AgentJail,
    egress_dir: &Path,
    mcp_log_level: Option<&str>,
    specialized_defs: &[tddy_discovery::agent_def::SpecializedAgentDef],
    grants: &tddy_daemon_sandbox::tool_jail::ToolJailGrants,
) -> Result<ExecPlan> {
    // What the in-jail `tddy-tools --mcp` server needs beyond the socket: where it logs, how
    // chatty it is, and the roster and tool seeds the session carries. Persisting its logs
    // (incl. specialized-subagent HTTP activity) lands failures on disk instead of in the agent's
    // captured MCP stderr.
    let mut mcp_env = subagent_env_overlay(specialized_defs);
    mcp_env.insert(
        "TDDY_TOOLS_LOG_FILE".to_string(),
        egress_dir
            .join("tddy-tools.mcp.log")
            .to_string_lossy()
            .into_owned(),
    );
    mcp_env.insert(
        "TDDY_TOOLS_ACCOUNTING_FILE".to_string(),
        egress_dir
            .join("accounting.json")
            .to_string_lossy()
            .into_owned(),
    );
    mcp_env.insert(
        "RUST_LOG".to_string(),
        mcp_log_level.unwrap_or(DEFAULT_MCP_RUST_LOG).to_string(),
    );
    // `SemanticSearch` is available only when the session carries a semantic index, which this app
    // never builds: it joins the withdrawn tools, as it does for every jail without one.
    let subagent_replaced =
        tddy_discovery::subagent::resolve_replaced_tools_for_defs(specialized_defs);
    let subagent_replaced_refs: Vec<&str> = subagent_replaced.iter().map(String::as_str).collect();
    let replaced_tools = effective_replaced_tools(&subagent_replaced_refs, false)
        .into_iter()
        .map(str::to_string)
        .collect();
    let mut plan = agent_exec_plan_with(
        agent,
        jail,
        &AgentSession {
            mcp_env,
            subagent_enabled: !specialized_defs.is_empty(),
            replaced_tools,
        },
    )?;
    plan.env.extend(grants.env.clone());
    let baseline_path = process_jail_env(Path::new(""), Path::new(""))
        .remove("PATH")
        .unwrap_or_default();
    plan.env.insert(
        "PATH".to_string(),
        format!("{}:{baseline_path}", grants.bin_dir.display()),
    );
    Ok(plan)
}

/// Log paths useful when the sandbox child fails before attach.
pub fn log_spawn_diagnostics(egress_dir: &Path, session_dir: &Path) {
    let project_root = session_dir.join("sandbox");
    let logs = format_sandbox_diagnostics_on(&tddy_fs::DiskFs, egress_dir, Some(&project_root));
    log::error!(target: "tddy_sandbox_app::spawn", "sandbox diagnostics:\n{logs}");
}

#[cfg(test)]
mod tests {
    use super::*;

    // ─── The session's own record, once the terminal is somebody else's ─────────

    /// A `sandboxed` session hands the controlling terminal to `claude`, so what its background
    /// tasks have to say cannot go to stderr — but it still has to be *somewhere*, or the one
    /// event that explains a wedged tool socket exists nowhere at all.
    #[test]
    fn a_quiet_trace_still_lands_in_the_sessions_trace_log() {
        // Given
        let session_dir = tempfile::tempdir().expect("temp session dir");

        // When
        spawn_trace_quietly(
            session_dir.path(),
            "the host tool IPC socket could not accept",
        );

        // Then
        let trace = crate::app_fs()
            .read_to_string(&session_dir.path().join("spawn.trace.log"))
            .expect("a quiet trace must still write the session's trace log");
        assert!(
            trace.contains("the host tool IPC socket could not accept"),
            "the trace log must hold what was not printed; it held: {trace}"
        );
    }

    // ─── Codebase-mode placement ────────────────────────────────────────────────
    //
    // Feature: docs/ft/coder/sandboxed-codebase-mode.md (criteria 2, 3)
    // Changeset: docs/dev/changesets/2026-09-05-sandboxed-codebase-mode-the-jail-holds-the-code.md

    /// Mounted mode mounts the repo and the persistent jail home, in that order — the agent works
    /// on the real project tree from inside the jail.
    #[test]
    fn build_sandbox_mounts_mounts_the_repo_and_scratch_home_in_mounted_mode() {
        // Given
        let repo = PathBuf::from("/tmp/repo");
        let scratch_home = PathBuf::from("/tmp/scratch-home");

        // When
        let mounts = build_sandbox_mounts(CodebaseMode::Mounted, &repo, &scratch_home);

        // Then
        assert_eq!(
            mounts.iter().map(|m| m.host.clone()).collect::<Vec<_>>(),
            vec![repo, scratch_home],
            "expected exactly [repo, scratch_home] in that order"
        );
    }

    /// Managed mode mounts only the persistent jail home — the repo is reached via
    /// `mcp__tddy-tools__*` calls relayed by the host, never mounted.
    #[test]
    fn build_sandbox_mounts_mounts_only_the_scratch_home_in_managed_mode() {
        // Given
        let repo = PathBuf::from("/tmp/repo");
        let scratch_home = PathBuf::from("/tmp/scratch-home");

        // When
        let mounts = build_sandbox_mounts(CodebaseMode::Managed, &repo, &scratch_home);

        // Then
        assert_eq!(
            mounts.iter().map(|m| m.host.clone()).collect::<Vec<_>>(),
            vec![scratch_home],
            "expected exactly [scratch_home] alone"
        );
    }

    /// Sandboxed mode is the placement where the *code* is what the jail holds, so the repo is
    /// mounted read-write — the opposite of managed mode, which shares its "the agent has no
    /// direct route to the checkout" property but reaches it the other way round.
    #[test]
    fn build_sandbox_mounts_mounts_the_repo_and_scratch_home_in_sandboxed_mode() {
        // Given
        let repo = PathBuf::from("/tmp/repo");
        let scratch_home = PathBuf::from("/tmp/scratch-home");

        // When
        let mounts = build_sandbox_mounts(CodebaseMode::Sandboxed, &repo, &scratch_home);

        // Then
        assert_eq!(
            mounts.iter().map(|m| m.host.clone()).collect::<Vec<_>>(),
            vec![repo, scratch_home],
            "the checkout must be inside the jail in sandboxed mode"
        );
    }

    // ─── The no-agent jail a sandboxed session spawns ───────────────────────────

    fn a_workspace_tools_runner_argv() -> Vec<String> {
        build_workspace_tools_runner_argv(WorkspaceToolsRunnerArgs {
            sandbox_runner_path: "/opt/tddy/tddy-sandbox-runner".to_string(),
            session_id: "sandboxed-codebase-session".to_string(),
            repo: PathBuf::from("/tmp/repo"),
            context_dir: PathBuf::from("/tmp/session/sandbox/context"),
            tool_ipc_socket: PathBuf::from("/tmp/tool_ipc.sock"),
            tddy_tools_path: "/opt/tddy/tddy-tools".to_string(),
            ready_marker: PathBuf::from("/tmp/session/sandbox/sandbox.ready"),
            grpc_socket: PathBuf::from("/tmp/session/sandbox/sandbox.grpc.sock"),
            grpc_listen_port: 45_501,
            egress_shim_port: 45_502,
        })
    }

    /// The value following `flag` in an argv, if the flag is present.
    fn value_after(argv: &[String], flag: &str) -> Option<String> {
        argv.iter()
            .position(|arg| arg == flag)
            .and_then(|i| argv.get(i + 1))
            .cloned()
    }

    /// The jail is spawned in the no-agent form, pointed at the checkout it serves tool calls
    /// against.
    #[test]
    fn a_sandboxed_codebase_jail_is_spawned_in_the_no_agent_workspace_tools_form() {
        // Given / When
        let argv = a_workspace_tools_runner_argv();

        // Then
        assert_eq!(
            value_after(&argv, "--workspace-tools").as_deref(),
            Some("/tmp/repo"),
            "the jail must serve tool calls against the checkout; argv was: {argv:?}"
        );
    }

    /// There is no agent in this jail, so nothing in its argv may describe one. A `--model` or
    /// `--claude-binary` reaching it would mean the wrong runner mode was spawned.
    #[test]
    fn a_sandboxed_codebase_jail_is_spawned_without_an_agent_binary_model_or_permission_mode() {
        // Given / When
        let argv = a_workspace_tools_runner_argv();

        // Then
        for agent_flag in [
            "--claude-binary",
            "--model",
            "--permission-mode",
            "--claude-arg",
            "--agent-kind",
            "--agent-binary",
        ] {
            assert!(
                !argv.iter().any(|arg| arg == agent_flag),
                "a jail with no agent must not carry {agent_flag}; argv was: {argv:?}"
            );
        }
    }

    /// The build runs in here, and a build fetches dependencies. The jail has no network of its
    /// own, so it is given the shim port whose CONNECT tunnels the host relay fulfills.
    #[test]
    fn a_sandboxed_codebase_jail_carries_an_egress_shim_port_for_its_build() {
        // Given / When
        let argv = a_workspace_tools_runner_argv();

        // Then
        assert_eq!(
            value_after(&argv, "--egress-shim-port").as_deref(),
            Some("45502"),
            "a jail that runs the build needs the host CONNECT relay; argv was: {argv:?}"
        );
    }

    /// The app attaches over the loopback-gRPC transport it already uses for every other session,
    /// not over the `--stdio` transport the daemon drives its workspace jails with.
    #[test]
    fn a_sandboxed_codebase_jail_is_reachable_over_the_apps_loopback_grpc_transport() {
        // Given / When
        let argv = a_workspace_tools_runner_argv();

        // Then
        assert_eq!(
            value_after(&argv, "--grpc-listen-port").as_deref(),
            Some("45501"),
            "argv was: {argv:?}"
        );
        assert!(
            !argv.iter().any(|arg| arg == "--stdio"),
            "the app owns no piped stdio for this jail; argv was: {argv:?}"
        );
    }

    /// `resolve_jail_cwd` starts Claude in the read-only context dir when in remote-codebase mode
    /// and no explicit `cwd` override was given.
    #[test]
    fn resolve_jail_cwd_returns_context_dir_when_remote_codebase_and_no_explicit_cwd() {
        // Given
        let repo = PathBuf::from("/tmp/repo");
        let context_dir = PathBuf::from("/tmp/context");

        // When
        let jail_cwd = resolve_jail_cwd(None, true, &repo, &context_dir);

        // Then
        assert_eq!(jail_cwd, context_dir);
    }

    /// `resolve_jail_cwd` starts Claude at the mounted repo root when not in remote-codebase mode
    /// and no explicit `cwd` override was given.
    #[test]
    fn resolve_jail_cwd_returns_repo_when_not_remote_codebase_and_no_explicit_cwd() {
        // Given
        let repo = PathBuf::from("/tmp/repo");
        let context_dir = PathBuf::from("/tmp/context");

        // When
        let jail_cwd = resolve_jail_cwd(None, false, &repo, &context_dir);

        // Then
        assert_eq!(jail_cwd, repo);
    }

    /// `resolve_jail_cwd` always honors an explicit `cwd` override verbatim, regardless of
    /// remote-codebase mode.
    #[test]
    fn resolve_jail_cwd_returns_explicit_cwd_verbatim_regardless_of_remote_codebase() {
        // Given
        let repo = PathBuf::from("/tmp/repo");
        let context_dir = PathBuf::from("/tmp/context");
        let explicit_cwd = PathBuf::from("/tmp/explicit");

        // When
        let jail_cwd_remote = resolve_jail_cwd(Some(&explicit_cwd), true, &repo, &context_dir);
        let jail_cwd_local = resolve_jail_cwd(Some(&explicit_cwd), false, &repo, &context_dir);

        // Then
        assert_eq!(jail_cwd_remote, explicit_cwd);
        assert_eq!(jail_cwd_local, explicit_cwd);
    }

    // ─── subagent_env_overlay ────────────────────────────────────────────────────
    //
    // Feature: docs/ft/coder/specialized-subagents.md, docs/ft/coder/managed-codebase-subagents.md
    // § Tool replacement

    fn a_def(name: &str, replaces: &[&str]) -> tddy_discovery::agent_def::SpecializedAgentDef {
        tddy_discovery::agent_def::SpecializedAgentDef {
            name: name.to_string(),
            label: None,
            model: "some-model".to_string(),
            base_url: "http://localhost:30000".to_string(),
            // These tests cover tool replacement in the env overlay, which reads no credential.
            api_key: None,
            system_prompt: None,
            system_prompt_path: None,
            tools: vec![tddy_discovery::agent_def::SubagentTool::Read],
            max_turns: 10,
            replaces: replaces.iter().map(|s| s.to_string()).collect(),
            usage_notes: None,
        }
    }

    /// With no defs given, the env overlay is empty — nothing is threaded into the in-jail
    /// `tddy-tools --mcp` process.
    #[test]
    fn subagent_env_overlay_is_empty_when_no_defs_are_given() {
        // Given / When
        let overlay = subagent_env_overlay(&[]);

        // Then
        assert!(
            overlay.is_empty(),
            "overlay must be empty with no defs given; got: {overlay:?}"
        );
    }

    /// A single resolved def carries `TDDY_SUBAGENT` (its name) and `TDDY_SUBAGENTS_JSON` (the
    /// serialized def).
    #[test]
    fn subagent_env_overlay_carries_name_and_json_for_a_single_def() {
        // Given
        let defs = vec![a_def("explorer", &["Grep", "Glob"])];

        // When
        let overlay = subagent_env_overlay(&defs);

        // Then
        assert_eq!(
            overlay.get("TDDY_SUBAGENT").map(String::as_str),
            Some("explorer")
        );
        let defs_json = overlay
            .get("TDDY_SUBAGENTS_JSON")
            .expect("TDDY_SUBAGENTS_JSON must be present");
        assert!(
            defs_json.contains("explorer"),
            "TDDY_SUBAGENTS_JSON must serialize the def; got: {defs_json}"
        );
    }

    /// Every seed this app emits also declares that the session's roster cannot change, in every
    /// codebase mode. The app resolves its roster once at startup and nothing can attach or detach
    /// afterwards, so the MCP server must answer from the seed rather than subscribe to a roster
    /// stream no standalone-app session serves.
    #[test]
    fn subagent_env_overlay_declares_that_the_sessions_roster_cannot_change() {
        // Given
        let defs = vec![a_def("explorer", &[])];

        // When
        let overlay = subagent_env_overlay(&defs);

        // Then
        assert_eq!(
            overlay
                .get("TDDY_SUBAGENT_ROSTER_STATIC")
                .map(String::as_str),
            Some("1")
        );
    }

    /// Multiple resolved defs carry a comma-joined `TDDY_SUBAGENT` name list and no
    /// `TDDY_SUBAGENT_REPLACES` (that key is single-agent-only).
    #[test]
    fn subagent_env_overlay_carries_comma_joined_names_for_multiple_defs() {
        // Given
        let defs = vec![
            a_def("explorer", &["Grep", "Glob"]),
            a_def("my-linter", &["ReadLints"]),
        ];

        // When
        let overlay = subagent_env_overlay(&defs);

        // Then
        assert_eq!(
            overlay.get("TDDY_SUBAGENT").map(String::as_str),
            Some("explorer,my-linter")
        );
        assert!(
            !overlay.contains_key("TDDY_SUBAGENT_REPLACES"),
            "TDDY_SUBAGENT_REPLACES is single-agent-only; got: {overlay:?}"
        );
    }

    /// With a single def, `TDDY_SUBAGENT_REPLACES` carries that def's own YAML-declared `replaces`
    /// set — there is no caller-facing override.
    #[test]
    fn subagent_env_overlay_single_agent_uses_declared_default() {
        // Given
        let defs = vec![a_def("explorer", &["Grep", "Glob"])];

        // When
        let overlay = subagent_env_overlay(&defs);

        // Then
        assert_eq!(
            overlay.get("TDDY_SUBAGENT_REPLACES").map(String::as_str),
            Some("Grep,Glob")
        );
    }
}
