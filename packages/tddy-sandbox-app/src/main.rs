//! Standalone terminal app: spawn darwin sandbox + Claude, attach via SessionChannel gRPC.
//!
//! No host `tddy-daemon` is required. The host process:
//! 1. Spawns `sandbox-exec` → `tddy-sandbox-runner` (in-jail gRPC + Claude PTY + tddy-tools MCP)
//! 2. Dials the sandbox `SessionChannel` on loopback
//! 3. Proxies your terminal stdin/stdout and relays tool calls + HTTP egress on the host
//!
//! ```bash
//! tddy-sandbox-app --repo /path/to/git/checkout --model opus
//! ```

use std::path::{Path, PathBuf};

use anyhow::Result;
use clap::Parser;
#[cfg(target_os = "linux")]
use tddy_sandbox_app::codebase_mode::managed_codebase_for_daemon_path;
use tddy_sandbox_app::codebase_mode::CodebaseMode;
use tddy_sandbox_app::codebase_mode::{refuse_unservable_codebase_home_dir, resolve_codebase_mode};
use tddy_sandbox_app::config;
#[cfg(target_os = "linux")]
use tddy_sandbox_app::daemon_client;
#[cfg(target_os = "macos")]
use tddy_sandbox_app::sandboxed_session::{
    provision, repo_build_home, ProvisioningInterrupted, SandboxedCodebaseParams,
};
#[cfg(target_os = "macos")]
use tddy_sandbox_app::{bridge, host_agent, spawn};

#[cfg(target_os = "macos")]
use spawn::{spawn_claude_sandbox, SpawnParams};
#[cfg(target_os = "macos")]
use std::sync::atomic::{AtomicBool, Ordering};
#[cfg(target_os = "macos")]
use std::sync::{Arc, Mutex};
#[cfg(target_os = "macos")]
use tddy_core::output::SESSIONS_SUBDIR;
#[cfg(target_os = "macos")]
use tddy_task::TaskRegistry;
#[cfg(target_os = "macos")]
use uuid::Uuid;

#[derive(Parser, Debug)]
#[command(
    name = "tddy-sandbox-app",
    about = "Spawn sandboxed Claude Code and attach your terminal (no host daemon)"
)]
struct Args {
    /// Git checkout to use as the sandbox worktree (tools run against this tree on the host).
    #[arg(long)]
    repo: PathBuf,

    /// Optional YAML config (schema: `config::SandboxAppConfig`). CLI flags override its values.
    /// Inline `subagents:` defs let you e.g. point an explorer agent at a local Ollama server
    /// without a separate agents dir.
    #[arg(long, short = 'c')]
    config: Option<PathBuf>,

    /// Base directory for session metadata (default: `$HOME/.tddy`).
    #[arg(long, env = "TDDY_SESSION_BASE")]
    session_base: Option<PathBuf>,

    /// The coding agent to jail, by its spec id in the tool registry (`claude`, `cursor`, …) —
    /// `<session-base>/tools/<id>.yaml` overrides the embedded spec, and the spec's own binary
    /// override (e.g. `TDDY_CLAUDE_BINARY`) names its binary. An id the registry does not hold is
    /// refused, naming the ones it does; one whose jailed session needs a provider account this app
    /// does not pass is refused too (`#agent-tools 10/12`).
    #[arg(long, default_value = "claude")]
    agent: String,

    /// Model passed to the agent (default: the chosen spec's `models.default`).
    #[arg(long)]
    model: Option<String>,

    /// Permission mode (e.g. auto, bypassPermissions, plan), for an agent whose spec takes one.
    #[arg(long)]
    permission_mode: Option<String>,

    /// Path to `tddy-tools` for in-jail MCP (default: sibling of this binary).
    #[arg(long)]
    tddy_tools_path: Option<String>,

    /// Path to `tddy-sandbox-runner` (default: sibling of this binary).
    #[arg(long)]
    sandbox_runner_path: Option<String>,

    /// Working directory for Claude inside the jail (default: the mounted repo root).
    #[arg(long)]
    cwd: Option<PathBuf>,

    /// `--codebase-mode sandboxed` only: the jail's `$HOME`, mounted read-write and reused across
    /// sessions. This is the **build home** — `~/.cargo`, `~/.bun` and every other dependency
    /// cache the confined build fills — so keeping it out of the session tree is what stops each
    /// session refetching them through the CONNECT relay.
    /// Default: `$HOME/.tddy/sandbox-codebase-home`.
    ///
    /// "Codebase home" and "build home" are one thing under two names: the flag, the config key
    /// and the banner say *codebase* home, because what an operator picks it for is a codebase;
    /// the code, the tests and the docs below say *build* home, because what fills it is a build.
    /// Only the flag's spelling is fixed — everything internal reads "build home".
    ///
    /// This names the *base*: the session's own home is a per-repository directory under it (see
    /// `sandboxed_session::repo_build_home`), so a build cannot leave anything behind for another
    /// repository's build to pick up. Within one repository it is deliberately shared across
    /// sessions — the same arrangement a developer's real `~/.cargo` already has when two builds
    /// run at once.
    ///
    /// Refused in any other mode rather than accepted and dropped: no other placement runs a build
    /// inside the jail, so there is no home for this to be the home of.
    #[arg(long, env = "TDDY_SANDBOX_CODEBASE_HOME")]
    codebase_home_dir: Option<PathBuf>,

    /// Remote-codebase mode: don't mount `--repo` into the jail. Claude sees only the
    /// (read-only) context dir and the persistent home; the real repo is reachable only via
    /// `mcp__tddy-tools__*` calls, which the host relays against the real `--repo` path. Matches
    /// the daemon's sandboxed-session isolation model (see docs/ft/daemon/remote-codebase-mode.md).
    /// Deprecated: prefer `--codebase-mode managed`, which this remains a working alias for.
    #[arg(long)]
    remote_codebase: bool,

    /// Codebase mode: `mounted` (default) mounts `--repo` read-write into the jail; `managed`
    /// keeps the repo unmounted, reaching it only via `mcp__tddy-tools__*` calls relayed by the
    /// host. `sandboxed` (macOS) inverts the placement — the checkout and its build run inside the
    /// jail and Claude runs on this host, reaching the checkout only via `mcp__tddy-tools__*` calls
    /// dispatched *into* it (see docs/ft/coder/sandboxed-codebase-mode.md). Supersedes
    /// `--remote-codebase` (still accepted as a working alias for `managed`).
    #[arg(long)]
    codebase_mode: Option<String>,

    /// Specialized agent to wire into the session, by def name, repeatable for multiple
    /// agents. When set, Claude gains the `subagent_new_session`/`subagent_prompt`/
    /// `subagent_cancel` MCP tools (see docs/ft/coder/specialized-subagents.md).
    #[arg(long = "specialized-agent")]
    specialized_agent: Vec<String>,

    /// Directory to resolve named agents from, in addition to the builtins (default:
    /// `<session-base>/agents`).
    #[arg(long)]
    agents_dir: Option<PathBuf>,

    /// `RUST_LOG` for the in-jail `tddy-tools --mcp` server; its logs (incl. specialized subagent
    /// HTTP activity) are persisted to `<session-dir>/egress/tddy-tools.mcp.log`. Overrides the
    /// config's `mcp_log_level`.
    #[arg(long)]
    mcp_log_level: Option<String>,

    /// Linux only: path to the running tddy-daemon's Unix socket. The Linux path talks to the
    /// daemon over gRPC instead of spawning the jail in-process. Default: resolves like the daemon
    /// itself — `${XDG_RUNTIME_DIR}/tddy-daemon.sock`, else `/run/tddy-daemon.sock`.
    #[arg(long)]
    daemon_socket: Option<PathBuf>,

    /// Enable debug logging for tddy sandbox components (HTTP/gRPC frame traces stay quiet).
    #[arg(short, long)]
    verbose: bool,

    /// Args after `--` are forwarded verbatim to the in-jail `claude`, appended after any
    /// `claude_args` from the config file (a trailing positional prompt therefore lands last).
    /// E.g. `-- --add-dir /extra "implement the feature"`.
    #[arg(last = true)]
    claude_args: Vec<String>,
}

/// Default `RUST_LOG` when `--verbose` is set and the env var is unset.
const VERBOSE_RUST_LOG: &str = "\
    info,\
    tddy_sandbox_app=debug,\
    tddy_daemon_sandbox::sandbox_session=debug,\
    tddy_sandbox_darwin=debug,\
    hyper=warn,\
    hyper_util=warn,\
    h2=warn,\
    tower=warn,\
    tonic=warn";

/// Where this session's own log lines go, given the placement its codebase mode implies.
///
/// Every other mode keeps the terminal: the agent is behind a jail and its output reaches the user
/// through a bridge this process owns, so writing log lines to stderr writes them to a surface
/// nothing else is drawing on. A `sandboxed` session does not keep it — `claude` runs here with
/// inherited stdio, holds the real controlling terminal and renders a full-screen UI on it, so a
/// single `log::info!` lands in the middle of somebody else's frame. The lines are worth keeping
/// and the terminal is not the place for them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LogDestination {
    /// This process owns the terminal; stderr is free.
    Stderr,
    /// Another program owns the terminal; append here instead.
    File(PathBuf),
}

/// The app's log file for a session that hands its terminal to the agent.
pub const SANDBOXED_LOG_FILE: &str = "sandbox-app.log";

/// Resolve where log lines belong, from the mode and the session base they would live under.
pub fn log_destination(mode: CodebaseMode, session_base: &Path) -> LogDestination {
    match mode {
        CodebaseMode::Sandboxed => LogDestination::File(session_base.join(SANDBOXED_LOG_FILE)),
        CodebaseMode::Mounted | CodebaseMode::Managed => LogDestination::Stderr,
    }
}

/// The session base a run will use: the flag, else the config, else `$HOME/.tddy`.
fn resolve_session_base(from_args: Option<&Path>, from_config: Option<&Path>) -> PathBuf {
    from_args
        .or(from_config)
        .map(Path::to_path_buf)
        .unwrap_or_else(default_session_base)
}

/// Start `env_logger`, pointed wherever [`log_destination`] says this session's lines belong.
///
/// A mode that cannot be resolved is not a reason to fail here — the run itself refuses it a few
/// lines later with a message that explains the flag. Logging to stderr until then costs nothing,
/// because a session that never starts never hands its terminal to an agent.
fn init_logging(args: &Args, cfg: &config::SandboxAppConfig) -> Result<()> {
    use anyhow::Context;
    let mode = resolve_codebase_mode(
        args.codebase_mode
            .as_deref()
            .or(cfg.codebase_mode.as_deref()),
        args.remote_codebase,
    )
    .unwrap_or(CodebaseMode::Mounted);
    let session_base =
        resolve_session_base(args.session_base.as_deref(), cfg.session_base.as_deref());

    let mut builder =
        env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info"));
    match log_destination(mode, &session_base) {
        LogDestination::Stderr => {}
        LogDestination::File(path) => {
            tddy_sandbox_app::app_fs()
                .create_dir_all(&session_base)
                .with_context(|| format!("create session base {}", session_base.display()))?;
            // The probe append of zero bytes is the open, and its error is the refusal the
            // `OpenOptions` call reported.
            tddy_sandbox_app::app_fs()
                .append(&path, b"")
                .with_context(|| format!("open app log {}", path.display()))?;
            builder.target(env_logger::Target::Pipe(Box::new(AppLogWriter {
                fs: tddy_sandbox_app::app_fs(),
                path: path.clone(),
            })));
            eprintln!(
                "app log: {} (this session's terminal belongs to the agent)",
                path.display()
            );
        }
    }
    builder.init();
    Ok(())
}

fn default_session_base() -> PathBuf {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/tmp"))
        .join(".tddy")
}

/// Where a `sandboxed` session's build keeps its `$HOME` when nothing named one: beside the
/// persistent agent homes under `~/.tddy/homes`, and outside the `sessions/` tree that is discarded with
/// the session it belongs to.
#[cfg(target_os = "macos")]
fn default_codebase_home_dir() -> PathBuf {
    default_session_base().join("sandbox-codebase-home")
}

/// The startup banner's agent-home lines: which persistent `$HOME` this session's agent runs from.
///
/// Empty for `sandboxed`, and that omission is the honest answer rather than a missing one. Those
/// homes belong to an agent *inside* a jail; a `sandboxed` session's agent is an ordinary host
/// process using the host's own home, and the jail home named here would be neither created nor
/// mounted. Printing it would tell an operator their credentials were confined when they are the
/// one thing in the session that is not.
#[cfg(target_os = "macos")]
fn agent_home_banner(
    mode: CodebaseMode,
    agent: &tddy_sandbox_app::agent_spec::ChosenAgent,
    tddy_home: &std::path::Path,
) -> Vec<String> {
    use tddy_actions_tools::HomeSection;
    if mode == CodebaseMode::Sandboxed {
        return Vec::new();
    }
    let Some(tool) = agent.defs.iter().find(|def| def.id == agent.tool.id) else {
        return Vec::new();
    };
    let home = match &tool.home {
        HomeSection::Persistent { key } => tddy_home.join("homes").join(key),
        HomeSection::Path { path } => path.clone(),
        HomeSection::Session => return Vec::new(),
    };
    vec![format!(
        "agent={} persistent_home={} (persistent across restarts)",
        agent.id,
        home.display()
    )]
}

/// Repoint `<session-base>/sessions/latest` at `<session_id>` (best-effort; failures are ignored —
/// it's a convenience pointer for finding the current session's logs, never load-bearing).
#[cfg(target_os = "macos")]
fn update_latest_session_symlink(session_base: &std::path::Path, session_id: &str) {
    #[cfg(unix)]
    {
        let sessions_dir = session_base.join(SESSIONS_SUBDIR);
        if tddy_sandbox_app::app_fs()
            .create_dir_all(&sessions_dir)
            .is_err()
        {
            return;
        }
        let link = sessions_dir.join("latest");
        let _ = tddy_sandbox_app::app_fs().remove_file(&link);
        // `libc::symlink` directly: the port has no link-creation operation, and creating a
        // link is a name-space act, not file content.
        let _ = symlink(session_id, &link);
    }
}

/// `env_logger`'s pipe into the app log: each write is one append through the port.
struct AppLogWriter {
    fs: std::sync::Arc<dyn tddy_fs::Fs>,
    path: PathBuf,
}

impl std::io::Write for AppLogWriter {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.fs.append(&self.path, buf)?;
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

#[cfg(target_os = "macos")]
fn symlink(target: &str, link: &Path) -> std::io::Result<()> {
    use std::os::unix::ffi::OsStrExt as _;
    let c_target = std::ffi::CString::new(target.as_bytes()).map_err(|_| {
        std::io::Error::new(std::io::ErrorKind::InvalidFilename, "target contains NUL")
    })?;
    let c_link = std::ffi::CString::new(link.as_os_str().as_bytes()).map_err(|_| {
        std::io::Error::new(std::io::ErrorKind::InvalidFilename, "link contains NUL")
    })?;
    if unsafe { libc::symlink(c_target.as_ptr(), c_link.as_ptr()) } != 0 {
        return Err(std::io::Error::last_os_error());
    }
    Ok(())
}

#[tokio::main]
async fn main() -> Result<()> {
    let args = Args::parse();

    // The task source behind session actions: fresh registries from this process, one per
    // session dir, so `wait` / `stop` reuse the one `start` spawned the job on.
    tddy_core::session_actions::runtime::set_tasks_factory(std::sync::Arc::new(
        tddy_task::TaskRegistryFactory,
    ));
    tddy_core::session_actions::runtime::set_action_runtime(std::sync::Arc::new(
        tddy_actions::ProcessRuntime,
    ));
    // The jail is spawned on this host's backend.
    let _ = tddy_daemon_sandbox_whole::install_platform_sandbox_backend();
    if args.verbose && std::env::var_os("RUST_LOG").is_none() {
        std::env::set_var("RUST_LOG", VERBOSE_RUST_LOG);
    }

    // Load the optional YAML config first; every CLI flag below overrides its config counterpart.
    // Ahead of the logger, because which codebase mode this session runs in decides where the
    // logger is allowed to write.
    let cfg = match args.config.as_deref() {
        Some(path) => config::SandboxAppConfig::load(path)?,
        None => config::SandboxAppConfig::default(),
    };
    init_logging(&args, &cfg)?;

    // macOS spawns the Seatbelt jail in-process; Linux drives a running tddy-daemon over gRPC.
    #[cfg(target_os = "macos")]
    {
        run_macos(args, cfg).await
    }
    #[cfg(target_os = "linux")]
    {
        run_linux(args, cfg).await
    }
    #[cfg(not(any(target_os = "macos", target_os = "linux")))]
    {
        let _ = (args, cfg);
        anyhow::bail!(
            "tddy-sandbox-app supports macOS (in-process Seatbelt jail) or Linux (via a running \
             tddy-daemon); this platform is unsupported"
        )
    }
}

/// Linux: send the resolved sandbox params to a running tddy-daemon and proxy the terminal to the
/// daemon-hosted sandboxed session (see `daemon_client`). The in-process Seatbelt path is macOS-only.
#[cfg(target_os = "linux")]
async fn run_linux(args: Args, cfg: config::SandboxAppConfig) -> Result<()> {
    // The daemon starts the session type it is asked for; this client asks for the default agent
    // only. Refused rather than started as a different agent than the one named.
    if args.agent != "claude" {
        anyhow::bail!(
            "--agent {}: the Linux daemon path starts the default agent's session only; \
             run on macOS, or use --agent claude",
            args.agent
        );
    }
    // `--codebase-mode`/`--remote-codebase` on the CLI win; otherwise fall back to config.
    let codebase_mode = args.codebase_mode.or(cfg.codebase_mode);
    let mode = resolve_codebase_mode(codebase_mode.as_deref(), args.remote_codebase)
        .map_err(|e| anyhow::anyhow!(e))?;
    let managed_codebase =
        managed_codebase_for_daemon_path(mode).map_err(|e| anyhow::anyhow!(e))?;
    // Resolved CLI-over-config, like every other flag here, so a `codebase_home_dir:` in the YAML
    // is caught by the same refusal that catches the flag. On this platform the mode that reads it
    // was already refused above, so this is every Linux session there is.
    let codebase_home_dir = args.codebase_home_dir.or(cfg.codebase_home_dir);
    refuse_unservable_codebase_home_dir(mode, codebase_home_dir.as_deref())
        .map_err(|e| anyhow::anyhow!(e))?;
    if managed_codebase {
        eprintln!(
            "codebase_mode=managed: repo not mounted; Claude reaches it only via mcp__tddy-tools__* calls"
        );
    }

    // Specialized-agent names come from the CLI flag and the config list. The daemon resolves each
    // name against its own `<tddyhome>/agents` (+ builtins), so inline `subagents:` defs in the app
    // config cannot be honored here — the daemon never sees them. Refuse rather than silently drop
    // a subagent the caller explicitly declared.
    if !cfg.subagents.is_empty() {
        anyhow::bail!(
            "inline `subagents:` defs are not supported on the Linux daemon path — the daemon \
             resolves specialized agents from its own <tddyhome>/agents. Use `--specialized-agent \
             <name>` / config `specialized_agents:` with agents the daemon already knows."
        );
    }
    let mut specialized_agents = args.specialized_agent;
    specialized_agents.extend(cfg.specialized_agents);

    // Config `claude_args` first, then CLI `-- <args>` — a trailing positional prompt lands last.
    let mut claude_args = cfg.claude_args;
    claude_args.extend(args.claude_args);

    // The default model is the chosen agent's spec's `models.default`, loaded without
    // resolving anything on this host — the daemon runs the agent, not this client.
    let session_base =
        resolve_session_base(args.session_base.as_deref(), cfg.session_base.as_deref());
    let model = match args.model.or(cfg.model) {
        Some(model) => model,
        None => tddy_sandbox_app::agent_spec::agent_default_model(&args.agent, &session_base)
            .map_err(|e| anyhow::anyhow!(e))?,
    };
    let permission_mode = args
        .permission_mode
        .or(cfg.permission_mode)
        .unwrap_or_else(|| "auto".to_string());

    daemon_client::run(daemon_client::DaemonClientParams {
        daemon_socket: args.daemon_socket,
        repo: args.repo,
        model,
        permission_mode,
        managed_codebase,
        // The refusal above leaves only the default agent, whose session type is its id's
        // `-cli` spelling.
        session_type: format!("{}-cli", args.agent),
        claude_args,
        specialized_agents,
    })
    .await
}

/// macOS: spawn the Seatbelt jail + Claude in-process and attach the terminal via SessionChannel
/// gRPC on loopback — the original no-daemon flow, unchanged.
#[cfg(target_os = "macos")]
async fn run_macos(args: Args, cfg: config::SandboxAppConfig) -> Result<()> {
    let session_id = Uuid::now_v7().to_string();
    let session_base =
        resolve_session_base(args.session_base.as_deref(), cfg.session_base.as_deref());
    let session_dir = session_base.join(SESSIONS_SUBDIR).join(&session_id);
    eprintln!("session_id={session_id}");
    eprintln!("session_dir={}", session_dir.display());
    // Best-effort convenience: repoint `<session-base>/sessions/latest` at this session so logs are
    // easy to find without copying the UUID (`tail -f ~/.tddy/sessions/latest/egress/*.log`).
    update_latest_session_symlink(&session_base, &session_id);
    eprintln!(
        "logs: {}/spawn.trace.log (host steps), {}/egress/ (in-jail runner after spawn)",
        session_dir.display(),
        session_dir.display()
    );
    if args.verbose {
        eprintln!("verbose logging enabled (RUST_LOG)");
    }

    // The registry holds what the agent is: its spec, its binary as this host resolves it, and the
    // definition its jail is lowered from. Refused here, before anything is created, when the id
    // names no coding agent or one whose jailed session needs an account this app cannot give.
    let agent = tddy_sandbox_app::agent_spec::choose_agent(&args.agent, &session_base)
        .map_err(|e| anyhow::anyhow!(e))?;

    // Resolved before the banner, because the banner depends on it: which homes a session actually
    // uses is a question about the placement, and `sandboxed` answers it differently.
    // `--codebase-mode`/`--remote-codebase` on the CLI win; otherwise fall back to config.
    let codebase_mode = args.codebase_mode.or(cfg.codebase_mode);
    let mode = resolve_codebase_mode(codebase_mode.as_deref(), args.remote_codebase)
        .map_err(|e| anyhow::anyhow!(e))?;

    for line in agent_home_banner(mode, &agent, &session_base) {
        eprintln!("{line}");
    }
    match mode {
        CodebaseMode::Managed => eprintln!(
            "codebase_mode=managed: repo not mounted; Claude reaches it only via mcp__tddy-tools__* calls"
        ),
        CodebaseMode::Sandboxed => eprintln!(
            "codebase_mode=sandboxed: the codebase and its build are confined; the agent runs on this host"
        ),
        CodebaseMode::Mounted => {}
    }

    // Named agents come from the CLI flag and the config list; inline defs come from the config.
    let mut named_agents = args.specialized_agent;
    named_agents.extend(cfg.specialized_agents);
    refuse_unservable_sandboxed_session(mode, &agent.spec).map_err(|e| anyhow::anyhow!(e))?;
    // Resolved the same way the modes that honour it resolve it (CLI over config), because a
    // working directory the config named is just as ignored as one the flag named.
    let cwd = args.cwd.or(cfg.cwd);
    refuse_unservable_cwd(mode, cwd.as_deref()).map_err(|e| anyhow::anyhow!(e))?;
    // The mirror of that refusal: `--cwd` is read by every mode but this one, and the build's
    // `$HOME` by this mode alone. Resolved CLI-over-config for the same reason — a path the config
    // named would be dropped just as silently as one the flag named.
    let codebase_home_base = args.codebase_home_dir.or(cfg.codebase_home_dir);
    refuse_unservable_codebase_home_dir(mode, codebase_home_base.as_deref())
        .map_err(|e| anyhow::anyhow!(e))?;

    let agents_dir = args
        .agents_dir
        .or(cfg.agents_dir)
        .unwrap_or_else(|| session_base.join("agents"));
    let specialized_defs =
        config::resolve_session_agents(&named_agents, &cfg.subagents, &agents_dir)?;

    // Every tool restriction is declared on the defs themselves (`replaces:`), and declaring it is
    // all it does: the union is withdrawn from the main agent and no def gains a role from which
    // tool name it named (docs/ft/daemon/session-agent-roster.md § Tool replacement, without
    // behaviour). Keep the replaced set for the host-side policy checks.
    let replaced_tools =
        tddy_discovery::subagent::resolve_replaced_tools_for_defs(&specialized_defs);
    if !replaced_tools.is_empty() {
        eprintln!("replaced_tools={}", replaced_tools.join(","));
    }
    if !specialized_defs.is_empty() {
        eprintln!(
            "specialized_agents={}",
            specialized_defs
                .iter()
                .map(|d| d.name.as_str())
                .collect::<Vec<_>>()
                .join(",")
        );

        // Readiness gate: wake every specialized agent's endpoint and wait until each answers
        // before starting the in-jail agent CLI, so a cold/unreachable model surfaces here instead
        // of stalling the main agent's first subagent call. No fallback — the CLI is never spawned
        // if warm-up fails.
        eprintln!(
            "waking {} specialized agent(s) before starting {} …",
            specialized_defs.len(),
            agent.id
        );
        let warmup_options = tddy_discovery::warmup::WarmupOptions::default();
        tokio::select! {
            res = tddy_discovery::warmup::warm_up_agents(&specialized_defs, &warmup_options) => {
                if let Err(e) = res {
                    eprintln!("specialized agent warm-up failed: {e}");
                    return Err(anyhow::anyhow!(e.to_string()));
                }
            }
            _ = tokio::signal::ctrl_c() => {
                eprintln!("interrupted");
                std::process::exit(130);
            }
        }
    }

    // Config `claude_args` first, then CLI `-- <args>` — a trailing positional prompt lands last.
    let mut claude_args = cfg.claude_args;
    claude_args.extend(args.claude_args);

    let model = args
        .model
        .or(cfg.model)
        .unwrap_or_else(|| agent.spec.agent.models.default.clone());
    let permission_mode = args
        .permission_mode
        .or(cfg.permission_mode)
        .unwrap_or_else(|| "auto".to_string());

    // The inverted placement forks the flow here and never rejoins it: there is no jail to attach a
    // terminal to and no in-jail agent to proxy, so none of the machinery below applies.
    if mode == CodebaseMode::Sandboxed {
        return run_sandboxed_codebase(SandboxedCodebaseRun {
            repo: args.repo,
            session_id,
            session_dir,
            agent,
            tddy_tools_path: args.tddy_tools_path.or(cfg.tddy_tools_path),
            sandbox_runner_path: args.sandbox_runner_path.or(cfg.sandbox_runner_path),
            codebase_home_base: codebase_home_base.unwrap_or_else(default_codebase_home_dir),
            model,
            permission_mode,
            claude_args,
            mcp_log_level: args.mcp_log_level.or(cfg.mcp_log_level),
            specialized_defs,
            replaced_tools,
        })
        .await;
    }

    // Captured before `model` and `agent` move into `SpawnParams` — used to build the
    // end-of-session token summary once the terminal bridge returns. The agent's usage binding says
    // where its transcripts live; an agent that declares none has only its tddy subagent rows.
    let model_for_summary = model.clone();
    let agent_id_for_summary = agent.id.clone();
    let usage_for_summary = agent.spec.agent.usage.clone();

    // Register the reusable-LSP executor before spawning the jail, so the spawn-time
    // availability check can gate the in-jail `Lsp*` tools, and relayed `Lsp*` tool calls
    // resolve to a real, reused language server. Uses its own task registry.
    {
        let lsp_registry = tddy_lsp::LspRegistry::new(
            tddy_lsp::LspAllowList::rust_only(),
            std::sync::Arc::new(TaskRegistry::new()) as std::sync::Arc<dyn tddy_task::Tasks>,
            std::time::Duration::from_secs(300),
        );
        let lsp = std::sync::Arc::new(tddy_lsp_executor::TddyLspExecutor::with_fs(
            tddy_lsp::LspAllowList::rust_only(),
            std::sync::Arc::new(lsp_registry.clone()),
            std::sync::Arc::new(tddy_fs::DiskFs),
            // The engine the sandbox app runs its builds with, serving the lsp
            // executor's target resolution.
            std::sync::Arc::new(tddy_build::TddyBuildEngine::plain(
                std::sync::Arc::new(tddy_fs::DiskFs),
                std::sync::Arc::new(tddy_task::TaskRegistryFactory),
                std::sync::Arc::new(tddy_actions::ProcessRuntime),
                std::sync::Arc::new(tddy_actions::tool::ProcessToolHost::new(
                    std::sync::Arc::new(tddy_fs::DiskFs),
                )),
            )),
        ));
        // The relay (which gates the in-jail `Lsp*` tools) and the tool engine (which answers
        // them) are given the same executor.
        tddy_toolcall::toolcall::register_lsp_executor(lsp.clone());
        tddy_tool_engine::register_lsp_executor(lsp);
        tokio::spawn(async move {
            let mut ticker = tokio::time::interval(std::time::Duration::from_secs(60));
            ticker.tick().await; // consume the immediate first tick
            loop {
                ticker.tick().await;
                lsp_registry.reap_idle().await;
            }
        });
    }

    let spawned = tokio::select! {
        res = spawn_claude_sandbox(SpawnParams {
            agent,
            tddy_home: session_base.clone(),
            repo: args.repo,
            session_id: session_id.clone(),
            model,
            permission_mode,
            tddy_tools_path: args.tddy_tools_path.or(cfg.tddy_tools_path),
            sandbox_runner_path: args.sandbox_runner_path.or(cfg.sandbox_runner_path),
            session_dir: session_dir.clone(),
            cwd,
            codebase_mode: mode,
            specialized_defs,
            agent_args: claude_args,
            mcp_log_level: args.mcp_log_level.or(cfg.mcp_log_level),
        }) => res?,
        _ = tokio::signal::ctrl_c() => {
            eprintln!("interrupted");
            std::process::exit(130);
        }
    };

    let task_registry = TaskRegistry::new();

    // Watch the spawned sandbox / in-jail Claude process: when it exits, flip `main_process_exited`
    // so the terminal bridge stops and the sandbox never lingers after the process it exists to
    // proxy is gone. The child is shared (via a Mutex) with the post-bridge reap below so both the
    // watcher's `try_wait` and the cleanup's `kill`/`wait` can reach it.
    let child = Arc::new(Mutex::new(spawned.handle.into_child()));
    let main_process_exited = Arc::new(AtomicBool::new(false));
    let watch_stop = Arc::new(AtomicBool::new(false));
    let watcher = std::thread::spawn({
        let child = Arc::clone(&child);
        let main_process_exited = Arc::clone(&main_process_exited);
        let watch_stop = Arc::clone(&watch_stop);
        move || loop {
            if watch_stop.load(Ordering::Relaxed) {
                break;
            }
            if matches!(child.lock().unwrap().try_wait(), Ok(Some(_))) {
                main_process_exited.store(true, Ordering::Relaxed);
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
    });

    let bridge_result = bridge::run_terminal_bridge(
        &spawned.ready_marker,
        &spawned.session_id,
        &spawned.worktree_path,
        &session_dir,
        task_registry,
        Arc::clone(&main_process_exited),
        replaced_tools,
    )
    .await;

    // Bridge is done — stop the watcher, then reap the child. `kill` is a no-op (logged) if the
    // process already exited on its own.
    watch_stop.store(true, Ordering::Relaxed);
    let _ = watcher.join();

    log::info!(target: "tddy_sandbox_app", "stopping sandbox session {session_id}");
    {
        let mut child = child.lock().unwrap();
        if let Err(e) = child.kill() {
            log::warn!(target: "tddy_sandbox_app", "kill sandbox child: {e}");
        }
        let _ = child.wait();
    }

    print_token_summary(
        &session_id,
        usage_for_summary.as_ref(),
        &tddy_usage::UsageContext {
            agent_home: Some(spawned.home.clone()),
            session_dir: session_dir.clone(),
            conversation_id: Some(session_id.clone()),
            worktree: None,
            agent_label: agent_id_for_summary,
            fallback_model: model_for_summary,
        },
    );

    if let Err(e) = bridge_result {
        spawn::log_spawn_diagnostics(&spawned.egress_dir, &spawned.session_dir);
        return Err(e);
    }

    Ok(())
}

/// What a `sandboxed` session cannot serve, refused before anything is spawned.
///
/// One combination, and it is structural: an agent whose spec cannot withdraw its own tools keeps
/// today's placement, because the mode withdraws the agent's native filesystem and shell tools so
/// that the jail is the only route to the checkout. An inverted placement could not make that
/// confinement claim for such an agent, and quietly keeping the old one would leave the caller
/// confining the agent under a flag that promises to confine the code.
///
/// A specialized agent is **not** such a combination, though this once refused one. The roster is
/// read by `tddy_tools::session_agents::subagents_from_env` in whichever process runs `tddy-tools --mcp`,
/// and this mode has one — on the host, spawned by the host agent from the MCP config the app
/// writes ([`host_agent::host_mcp_env`]). What it never had is an *in-jail* one, which the roster
/// never needed.
///
/// Any other mode is served exactly as it is today: this refuses a combination, never a mode.
#[cfg(target_os = "macos")]
fn refuse_unservable_sandboxed_session(
    mode: CodebaseMode,
    agent: &tddy_coding_agent_specs::CodingAgentSpec,
) -> Result<(), String> {
    if mode != CodebaseMode::Sandboxed {
        return Ok(());
    }
    if agent.agent.tool_deny.flag().is_none()
        || !agent
            .agent
            .variants
            .contains_key(tddy_coding_agent_specs::HOST_AGENT_VARIANT)
    {
        return Err(format!(
            "--codebase-mode sandboxed cannot be combined with --agent {id}: the mode withdraws the \
             agent's native filesystem and shell tools so that the jail is the only route to the \
             checkout, and {id}'s spec declares no way to withdraw them (no tool_deny flag, or no \
             host_agent variant). Use an agent that does, or keep today's placement with \
             --codebase-mode mounted or managed.",
            id = agent.id
        ));
    }
    Ok(())
}

/// Refuse `--cwd` in a `sandboxed` session, where there is no in-jail agent to place.
///
/// The flag names the working directory of an agent *inside the jail*, and every other mode honours
/// it there. This mode's jail holds a tool engine and a build; its agent is a host process whose
/// working directory is the checkout, because that is what makes it an agent for this project.
/// Neither meaning is the one the caller asked for, so the session says so instead of starting and
/// leaving them to believe the agent moved.
#[cfg(target_os = "macos")]
fn refuse_unservable_cwd(mode: CodebaseMode, cwd: Option<&std::path::Path>) -> Result<(), String> {
    match (mode, cwd) {
        (CodebaseMode::Sandboxed, Some(cwd)) => Err(format!(
            "--codebase-mode sandboxed cannot be combined with --cwd ({}): the flag places an \
             agent inside the jail, and this mode's jail has no agent in it — the agent runs on \
             this host, with the checkout as its working directory. Drop --cwd, or use \
             --codebase-mode mounted or managed.",
            cwd.display()
        )),
        _ => Ok(()),
    }
}

/// A `sandboxed` session, as `run_macos` resolved it.
#[cfg(target_os = "macos")]
struct SandboxedCodebaseRun {
    repo: PathBuf,
    session_id: String,
    session_dir: PathBuf,
    /// The agent that runs on this host, resolved from the registry.
    agent: tddy_sandbox_app::agent_spec::ChosenAgent,
    tddy_tools_path: Option<String>,
    sandbox_runner_path: Option<String>,
    /// Where this host keeps its build homes (the `--codebase-home-dir` base). The session's own
    /// is a per-repository directory under it — see [`repo_build_home`].
    codebase_home_base: PathBuf,
    model: String,
    permission_mode: String,
    claude_args: Vec<String>,
    mcp_log_level: Option<String>,
    /// The session's resolved specialized-agent defs, resolved the same way every other mode
    /// resolves them ([`config::resolve_session_agents`]) and warmed up by the same gate. They are
    /// seeded into the host `tddy-tools --mcp` server rather than an in-jail one, which is the only
    /// thing about them this placement changes.
    specialized_defs: Vec<tddy_discovery::agent_def::SpecializedAgentDef>,
    /// The union of what those defs `replaces:`, withdrawn from the host agent at its argv.
    replaced_tools: Vec<String>,
}

/// What the jail is provisioned with, from what the command line resolved.
///
/// A named function rather than a literal inside [`run_sandboxed_codebase`], because one of these
/// fields is a security boundary and the wrong value for it type-checks.
/// [`SandboxedCodebaseParams::repo_build_home`] is *this repository's* `$HOME`;
/// [`SandboxedCodebaseRun::codebase_home_base`] is the base holding every repository's, and it is
/// a `PathBuf` that fits the field just as well. Handing the base over would give every checkout
/// on the host one shared build home — the cross-repo poisoning channel the keying closes — and
/// would do it silently, since a shared home works. Resolving it in one place gives that step a
/// name a test can hold to.
#[cfg(target_os = "macos")]
fn sandboxed_codebase_params(
    run: &SandboxedCodebaseRun,
    canonical_repo: PathBuf,
    tddy_tools_path: String,
) -> SandboxedCodebaseParams {
    let build_home = repo_build_home(&run.codebase_home_base, &canonical_repo);
    SandboxedCodebaseParams {
        repo: canonical_repo,
        session_id: run.session_id.clone(),
        session_dir: run.session_dir.clone(),
        sandbox_runner_path: run.sandbox_runner_path.clone(),
        tddy_tools_path: Some(tddy_tools_path),
        repo_build_home: build_home,
    }
}

/// macOS, `--codebase-mode sandboxed`: confine the checkout and run the agent here.
///
/// The inversion of [`run_macos`]'s other two paths, and much shorter than either, because almost
/// everything they do is about an agent that is behind a jail. This one is not: `claude` is an
/// ordinary child of this process with inherited stdin/stdout/stderr, so it holds the real
/// controlling terminal and Ctrl-C, window resize and `$TERM` are the terminal's own business. No
/// PTY, no terminal bridge, no OSC resize convention — the only thing between the agent and the
/// checkout is the tool socket.
#[cfg(target_os = "macos")]
async fn run_sandboxed_codebase(run: SandboxedCodebaseRun) -> Result<()> {
    use anyhow::Context;

    // Resolved once, for both ends: the jail is told which `tddy-tools` it holds, and the agent's
    // MCP server on this host runs that same one. A session pointed at a specific build must not
    // get it on one side of the boundary and the default sibling on the other.
    let tddy_tools_path = tddy_daemon_sandbox::sandbox_session::resolve_tddy_tools_path(
        run.tddy_tools_path.as_deref(),
    );

    // The build home is keyed on the *canonical* checkout, so a repo reached by two spellings —
    // a symlink, a trailing slash — is one repository with one home rather than two.
    let repo = run
        .repo
        .canonicalize()
        .with_context(|| format!("canonicalize repo {}", run.repo.display()))?;
    let params = sandboxed_codebase_params(&run, repo, tddy_tools_path.clone());
    eprintln!(
        "codebase_home_dir={} (the jail's $HOME for this repo, persistent across sessions)",
        params.repo_build_home.display()
    );

    // Ctrl-C is `provision`'s own business, not something to race it with from out here: it owns
    // the jail's handle, and a handle dropped mid-flight kills nothing.
    let session = match provision(params).await {
        Ok(session) => session,
        Err(e) if e.downcast_ref::<ProvisioningInterrupted>().is_some() => {
            eprintln!("interrupted");
            std::process::exit(130);
        }
        Err(e) => return Err(e),
    };

    eprintln!(
        "jail: tddy-sandbox-runner --workspace-tools {} (egress via host CONNECT relay on \
         127.0.0.1:{})",
        session.worktree().display(),
        session.egress_shim_port()
    );
    eprintln!(
        "host tools withdrawn: {}",
        run.agent
            .spec
            .agent
            .variants
            .get(tddy_coding_agent_specs::HOST_AGENT_VARIANT)
            .map(|variant| variant.withdraw_native.join(", "))
            .unwrap_or_default()
    );

    let argv = host_agent::build_host_agent_argv(host_agent::HostAgentArgs {
        agent: run.agent.clone(),
        model: run.model.clone(),
        permission_mode: run.permission_mode,
        session_id: run.session_id.clone(),
        // The session's host-only directory, which is the one part of its tree the jail has no
        // grant over. What goes in here is the MCP config, whose `command` and `env` this host
        // executes unconfined on every reconnect — put it anywhere the jail can write and a
        // hostile build gets a shell on the host by editing a file.
        host_config_dir: session.host_dir().to_path_buf(),
        tddy_tools_path: PathBuf::from(tddy_tools_path),
        tool_ipc_socket: session.tool_ipc_socket().to_path_buf(),
        claude_args: run.claude_args,
        mcp_log_level: run.mcp_log_level,
        egress_dir: Some(session.egress_dir().to_path_buf()),
        replaced_tools: run.replaced_tools,
        specialized_defs: run.specialized_defs,
    })?;

    // The agent owns the terminal, so Ctrl-C is *its* interrupt: SIGINT reaches every process in
    // the foreground group, and this one has to survive it to tear the jail down afterwards.
    // Registering a handler that does nothing replaces the default disposition, which would kill
    // this process and leave the jail with nobody to reap it.
    let interrupts = tokio::spawn(async { while tokio::signal::ctrl_c().await.is_ok() {} });

    let worktree = session.worktree().to_path_buf();
    let status = tokio::task::spawn_blocking(move || {
        std::process::Command::new(&argv[0])
            .args(&argv[1..])
            // The checkout, because an agent whose working directory is somewhere else is a
            // generic agent rather than this project's. What the directory does *not* buy the
            // repository is a way to run something here: its `.claude/settings.json` hooks and its
            // `.mcp.json` servers are both refused at the argv (`build_host_agent_argv`), and
            // acting on the checkout is what the agent cannot do except by asking the jail.
            .current_dir(&worktree)
            .status()
    })
    .await
    .context("host agent task join")?
    .context("run the host agent")?;

    interrupts.abort();
    session.stop();

    // The agent ran unconfined with the host's own `~/.claude`, so that is where its transcript is
    // — not in a jail home, which this mode has none of. With no `$HOME` there is no such tree, and
    // a summary gathered from a stand-in path prints an empty table that reads like a session which
    // spent no tokens; say why instead.
    match host_home(std::env::var_os("HOME")) {
        Ok(home) => print_token_summary(
            &run.session_id,
            run.agent.spec.agent.usage.as_ref(),
            &tddy_usage::UsageContext {
                agent_home: Some(home),
                session_dir: run.session_dir.clone(),
                conversation_id: Some(run.session_id.clone()),
                worktree: Some(session.worktree().to_path_buf()),
                agent_label: run.agent.id.clone(),
                fallback_model: run.model.clone(),
            },
        ),
        Err(reason) => eprintln!("no token summary: {reason}"),
    }

    if !status.success() {
        anyhow::bail!("the host agent exited with {status}");
    }
    Ok(())
}

/// This host's `$HOME`, where an unconfined agent keeps its `~/.claude`, or why there is none.
///
/// Takes the environment's answer rather than reading it, so the "and if there isn't one?" case is
/// a value a caller can handle and a test can name.
#[cfg(target_os = "macos")]
fn host_home(env_home: Option<std::ffi::OsString>) -> Result<PathBuf, String> {
    env_home.map(PathBuf::from).ok_or_else(|| {
        "HOME is unset, so the host agent's transcript under ~/.claude cannot be located"
            .to_string()
    })
}

/// Print the per-conversation token breakdown for the finished session to stderr.
///
/// The snapshot is [`tddy_usage::gather_session_usage`]: the conversations the agent's `usage`
/// binding reads (none when the agent declares no binding), then the tddy subagent conversations
/// the in-jail MCP server wrote to `<session_dir>/egress/accounting.json`.
///
/// macOS-only: the in-process `run_macos` flow spawns and reaps the agent itself, so it is the only
/// path that can read the finished transcript. The Linux path delegates the session lifecycle to
/// the daemon (`run_linux` → `daemon_client::run`) and never reaps the agent here, so it has no
/// summary to print.
#[cfg(target_os = "macos")]
fn print_token_summary(
    session_id: &str,
    usage: Option<&tddy_usage::UsageSection>,
    ctx: &tddy_usage::UsageContext,
) {
    let records = tddy_usage::gather_session_usage_on(&tddy_fs::DiskFs, usage, ctx);

    eprintln!(
        "{}",
        tddy_usage::token_accounting::format_token_summary(session_id, &records)
    );
}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    use super::*;
    use std::path::Path;

    // ─── What a sandboxed session serves, and the one thing it refuses ──────────
    //
    // Feature: docs/ft/coder/sandboxed-codebase-mode.md (criterion 14, § What is deliberately not
    // in scope)
    // Changeset: docs/dev/changesets/2026-09-05-sandboxed-codebase-mode-the-jail-holds-the-code.md

    const NO_AGENTS_DIR: &str = "/nonexistent-agents-dir-for-tests";

    /// The embedded spec of agent `id`, with no binary resolved: the refusals read declarations only.
    fn the_spec_of(id: &str) -> tddy_coding_agent_specs::CodingAgentSpec {
        tddy_coding_agent_specs::embedded_spec(id).expect("an embedded agent spec")
    }

    /// An agent as the registry would hand it over, resolved to a binary that exists nowhere.
    fn a_chosen_agent(id: &str) -> tddy_sandbox_app::agent_spec::ChosenAgent {
        tddy_sandbox_app::agent_spec::ChosenAgent {
            id: id.to_string(),
            spec: the_spec_of(id),
            defs: Vec::new(),
            tool: tddy_actions_tools::ResolvedTool {
                id: id.to_string(),
                command: id.to_string(),
                binary: PathBuf::from("/usr/local/bin").join(id),
                reads: Vec::new(),
                network: Default::default(),
            },
            deps: Vec::new(),
        }
    }

    fn an_agent_named(name: &str) -> Vec<String> {
        vec![name.to_string()]
    }

    /// An agent def as the app config carries one inline, defining and activating it in one place.
    fn an_inline_agent_def(name: &str) -> tddy_discovery::agent_def::SpecializedAgentDef {
        tddy_discovery::agent_def::SpecializedAgentDef {
            name: name.to_string(),
            label: None,
            model: "qwen2.5-coder:7b".to_string(),
            base_url: "http://localhost:11434".to_string(),
            api_key: None,
            system_prompt: None,
            system_prompt_path: None,
            tools: vec![tddy_discovery::agent_def::SubagentTool::Read],
            max_turns: 10,
            replaces: vec![],
            usage_notes: None,
        }
    }

    /// Cursor's tool surface is not withdrawable the way Claude's `--disallowedTools` makes
    /// Claude's, so an inverted placement could not make the confinement claim. Keeping today's
    /// placement quietly would leave the caller confining the agent under a flag that promises to
    /// confine the code.
    #[test]
    fn a_sandboxed_session_refuses_a_cursor_agent() {
        // Given / When
        let message =
            refuse_unservable_sandboxed_session(CodebaseMode::Sandboxed, &the_spec_of("cursor"))
                .expect_err(
                    "a sandboxed session must refuse an agent whose tools it cannot withdraw",
                );

        // Then
        assert!(
            message.contains("cursor") && message.contains("sandboxed"),
            "the refusal must name both halves of the combination it rejects; message was: \
             {message}"
        );
    }

    /// The combination the mode exists for: a plain Claude agent.
    #[test]
    fn a_sandboxed_session_with_a_plain_claude_agent_is_served() {
        // Given / When
        let served =
            refuse_unservable_sandboxed_session(CodebaseMode::Sandboxed, &the_spec_of("claude"));

        // Then
        assert_eq!(served, Ok(()));
    }

    /// The refusal is about Cursor's tool surface, not about this placement as such: a mounted
    /// session keeps serving exactly what it serves today.
    #[test]
    fn a_mounted_session_still_serves_a_cursor_agent() {
        // Given / When
        let served =
            refuse_unservable_sandboxed_session(CodebaseMode::Mounted, &the_spec_of("cursor"));

        // Then
        assert_eq!(served, Ok(()));
    }

    /// The roster a sandboxed session ends up wiring in, by the two steps `run_macos` takes: refuse
    /// what this placement cannot serve, then resolve what was asked for. Returns the names,
    /// because that is what "wired in" means to a caller.
    fn what_a_sandboxed_session_wires_in(
        named: &[String],
        inline: &[tddy_discovery::agent_def::SpecializedAgentDef],
        agents_dir: &Path,
    ) -> Result<Vec<String>, String> {
        refuse_unservable_sandboxed_session(CodebaseMode::Sandboxed, &the_spec_of("claude"))?;
        config::resolve_session_agents(named, inline, agents_dir)
            .map(|defs| defs.into_iter().map(|def| def.name).collect())
            .map_err(|e| e.to_string())
    }

    /// A named agent is served, not refused: the roster is read from the env of whichever process
    /// runs `tddy-tools --mcp`, and this mode has one — on the host, spawned by the host agent.
    #[test]
    fn a_sandboxed_session_wires_in_a_named_specialized_agent() {
        // Given
        let agents_dir = tempfile::tempdir().expect("agents dir");
        tddy_sandbox_app::app_fs()
            .write(
                &agents_dir.path().join("explorer.yaml"),
                "name: explorer\nmodel: qwen2.5-coder:7b\nbase_url: http://localhost:11434\n"
                    .as_bytes(),
            )
            .expect("write the def");

        // When
        let wired =
            what_a_sandboxed_session_wires_in(&an_agent_named("explorer"), &[], agents_dir.path());

        // Then
        assert_eq!(wired, Ok(vec!["explorer".to_string()]));
    }

    /// The other shape the mode used to refuse: a def written inline in the app config, which no
    /// `<tddyhome>/agents` directory needs to hold.
    #[test]
    fn a_sandboxed_session_wires_in_an_inline_subagent_def() {
        // Given
        let inline = [an_inline_agent_def("local-coder")];

        // When
        let wired = what_a_sandboxed_session_wires_in(&[], &inline, Path::new(NO_AGENTS_DIR));

        // Then
        assert_eq!(wired, Ok(vec!["local-coder".to_string()]));
    }

    // ─── What a sandboxed session says about itself before it starts ────────────

    /// `--cwd` names the working directory of an agent *inside the jail*, and this mode's jail has
    /// no agent in it. Carrying the flag into the session unread would let a caller believe they
    /// had moved the agent somewhere they had not.
    #[test]
    fn a_sandboxed_session_refuses_a_working_directory_override() {
        // Given / When
        let message = refuse_unservable_cwd(
            CodebaseMode::Sandboxed,
            Some(Path::new("/Users/dev/code/app/packages/api")),
        )
        .expect_err("a sandboxed session must refuse a flag it cannot honour");

        // Then
        assert!(
            message.contains("--cwd") && message.contains("sandboxed"),
            "the refusal must name both halves of the combination it rejects; message was: \
             {message}"
        );
    }

    /// The refusal is about this placement, not about `--cwd`: the modes that put the agent in the
    /// jail keep honouring it exactly as they do today.
    #[test]
    fn a_mounted_session_still_honours_a_working_directory_override() {
        // Given / When
        let served = refuse_unservable_cwd(
            CodebaseMode::Mounted,
            Some(Path::new("/Users/dev/code/app/packages/api")),
        );

        // Then
        assert_eq!(served, Ok(()));
    }

    /// `id` as the registry hands it over, with the tool definition its persistent home is read from.
    fn a_chosen_agent_with_a_persistent_home(
        id: &str,
    ) -> tddy_sandbox_app::agent_spec::ChosenAgent {
        let mut agent = a_chosen_agent(id);
        let (path, yaml) = tddy_coding_agent_specs::builtin_specs()
            .into_iter()
            .find(|(path, _)| path.ends_with(&format!("/{id}.yaml")))
            .expect("an embedded spec");
        agent.defs =
            vec![tddy_actions_tools::ToolDef::parse(Path::new(path), yaml)
                .expect("a tool definition")];
        agent
    }

    /// The jail homes the banner names belong to an agent *inside* a jail. A `sandboxed` session's
    /// agent runs on this host with the real `~/.claude`, and that home is never created or
    /// mounted — printing it would tell an operator their credentials were confined when they are
    /// the one thing in the session that is not.
    #[test]
    fn a_sandboxed_sessions_banner_names_no_jail_agent_home() {
        // Given / When
        let lines = agent_home_banner(
            CodebaseMode::Sandboxed,
            &a_chosen_agent_with_a_persistent_home("claude"),
            Path::new("/Users/dev/.tddy"),
        );

        // Then
        assert_eq!(lines, Vec::<String>::new());
    }

    /// …and the modes whose agent really does live in that home still say so.
    #[test]
    fn a_mounted_sessions_banner_names_the_jail_home_its_agent_runs_from() {
        // Given / When
        let lines = agent_home_banner(
            CodebaseMode::Mounted,
            &a_chosen_agent_with_a_persistent_home("claude"),
            Path::new("/Users/dev/.tddy"),
        );

        // Then
        assert!(
            lines
                .iter()
                .any(|line| line.contains("/Users/dev/.tddy/homes/claude")),
            "a mounted session's agent runs from the jail home and the banner must say so; \
             lines were: {lines:?}"
        );
    }

    /// The token summary is read out of the agent's transcript under `~/.claude`. With no `$HOME`
    /// there is no such tree, and a summary computed against `/` would print an empty table that
    /// reads like a session which used no tokens.
    #[test]
    fn a_missing_home_is_reported_rather_than_summarised_against_the_filesystem_root() {
        // Given / When
        let refused = host_home(None)
            .expect_err("a host with no $HOME has nowhere to read the agent's transcript from");

        // Then
        assert!(
            refused.contains("HOME"),
            "the reason must name what is missing; message was: {refused}"
        );
    }

    // ─── Where a sandboxed session's build keeps its home ───────────────────────
    //
    // Feature: docs/ft/coder/sandboxed-codebase-mode.md
    // Changeset: docs/dev/changesets/2026-09-05-sandboxed-codebase-mode-the-jail-holds-the-code.md

    /// A `sandboxed` session hands its terminal to the agent, so its log lines go to a file. A
    /// `log::info!` on stderr lands in the middle of the frame Claude Code is drawing.
    #[test]
    fn a_sandboxed_session_logs_to_a_file_because_the_agent_owns_the_terminal() {
        // Given
        let base = Path::new("/Users/dev/.tddy");

        // When
        let destination = log_destination(CodebaseMode::Sandboxed, base);

        // Then
        assert_eq!(
            destination,
            LogDestination::File(base.join(SANDBOXED_LOG_FILE)),
            "a session that does not own its terminal must not write to it"
        );
    }

    /// The other two modes keep the terminal — the agent is behind a jail and reaches the user
    /// through a bridge this process owns — so stderr stays the destination.
    #[test]
    fn a_mounted_session_keeps_logging_to_the_terminal_it_owns() {
        // Given / When
        let destination = log_destination(CodebaseMode::Mounted, Path::new("/Users/dev/.tddy"));

        // Then
        assert_eq!(destination, LogDestination::Stderr);
    }

    /// Managed mode jails the agent too, so it is on the same side of this line as mounted.
    #[test]
    fn a_managed_session_keeps_logging_to_the_terminal_it_owns() {
        // Given / When
        let destination = log_destination(CodebaseMode::Managed, Path::new("/Users/dev/.tddy"));

        // Then
        assert_eq!(destination, LogDestination::Stderr);
    }

    /// The build's `$HOME` holds the dependency caches every `sandboxed` session on this host
    /// refills — so by default it sits directly under `~/.tddy`, beside the persistent agent homes
    /// and outside `sessions/`, which is the tree a finished session takes with it.
    #[test]
    fn the_default_build_home_sits_directly_under_the_hosts_tddy_dir() {
        // Given
        let tddy_dir = default_session_base();

        // When
        let build_home = default_codebase_home_dir();

        // Then
        assert_eq!(
            build_home.parent(),
            Some(tddy_dir.as_path()),
            "the default build home must be a direct child of {}, not nested in a session; it was \
             {}",
            tddy_dir.display(),
            build_home.display()
        );
    }

    /// The helper above is only half the protection: the base is a `PathBuf` and so is the home
    /// keyed out of it, so a session wired to pass `codebase_home_base` straight to
    /// [`SandboxedCodebaseParams::repo_build_home`] compiles and runs — and every checkout on the
    /// host is back to one shared `$HOME`. So this asks the question of the wiring: two sessions,
    /// two repositories, one base, as an operator's second `tddy-sandbox-app` invocation of the
    /// day produces them.
    #[test]
    fn two_sessions_against_different_repositories_are_provisioned_with_different_build_homes() {
        // Given — one host, one build-home base, two checkouts
        let base = PathBuf::from("/Users/dev/.tddy/sandbox-codebase-home");

        // When
        let audited = sandboxed_codebase_params(
            &a_sandboxed_run(&base),
            PathBuf::from("/Users/dev/code/my-app"),
            "/opt/tddy/tddy-tools".to_string(),
        );
        let unaudited = sandboxed_codebase_params(
            &a_sandboxed_run(&base),
            PathBuf::from("/Users/dev/code/a-cloned-fork"),
            "/opt/tddy/tddy-tools".to_string(),
        );

        // Then
        assert_ne!(
            audited.repo_build_home, unaudited.repo_build_home,
            "two repositories provisioned from one base must not be handed the same jail $HOME"
        );
    }

    /// …and neither of them is the base itself, which is the shape the mistake takes: a base
    /// mounted as one jail's `$HOME` is every other repository's home mounted with it.
    #[test]
    fn a_sessions_build_home_is_never_the_base_every_repository_shares() {
        // Given
        let base = PathBuf::from("/Users/dev/.tddy/sandbox-codebase-home");

        // When
        let params = sandboxed_codebase_params(
            &a_sandboxed_run(&base),
            PathBuf::from("/Users/dev/code/my-app"),
            "/opt/tddy/tddy-tools".to_string(),
        );

        // Then
        assert_eq!(
            params.repo_build_home.parent(),
            Some(base.as_path()),
            "the jail's $HOME must be a directory under the base, not the base; it was {}",
            params.repo_build_home.display()
        );
    }

    /// A `sandboxed` run as the command line resolves one, with everything but the build-home base
    /// left at whatever a session that never starts would carry.
    fn a_sandboxed_run(codebase_home_base: &Path) -> SandboxedCodebaseRun {
        SandboxedCodebaseRun {
            repo: PathBuf::from("/Users/dev/code/my-app"),
            session_id: "019d1e2f-3456-7890-abcd-ef0123456789".to_string(),
            session_dir: PathBuf::from("/Users/dev/.tddy/sessions/019d1e2f"),
            agent: a_chosen_agent("claude"),
            tddy_tools_path: None,
            sandbox_runner_path: None,
            codebase_home_base: codebase_home_base.to_path_buf(),
            model: "opus".to_string(),
            permission_mode: "auto".to_string(),
            claude_args: vec![],
            mcp_log_level: None,
            specialized_defs: vec![],
            replaced_tools: vec![],
        }
    }
}
