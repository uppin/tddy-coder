//! Run logic shared by tddy-coder and tddy-demo binaries.
//!
//! Args is the common runtime type. CoderArgs and DemoArgs are CLI parser types
//! with different agent constraints; both convert to Args via From.

use crate::codex_binaries::resolve_codex_binary;
use crate::livekit_terminal::terminal_and_codex_oauth_for_livekit;
use crate::provider_route_arg::load_provider_route;
use crate::spec_backend_build::{create_workflow_backend, BackendPorts, BinaryPathFlags};
use anyhow::Context;
use clap::Parser;
use std::io::{self, IsTerminal, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use tddy_core::workflow::graph::ExecutionStatus;
use tddy_core::{
    get_session_for_tag, output::SESSIONS_SUBDIR, read_changeset_on, read_session_metadata_on,
    CodingBackend, GoalId, PendingWorkflowStart, SharedBackend, WorkflowEngine, WorkflowRecipe,
};
use tddy_discovery_api::api::agent_def::AgentDefSource;
use tddy_workflow_recipes::{parse_evaluate_response, parse_refactor_response};

use crate::participant_host::{
    participant_join_from_cli, serve_until_ended, ParticipantHost, ParticipantJoin,
    ParticipantOptions, SessionParticipantHost, PARTICIPANT_TOKEN_TTL,
};
use crate::plain;
use crate::recipe::RunGit;
use crate::tty::should_run_tui;
use tddy_core::Presenter;

use crate::workflow_host::workflow_host;

use crate::disable_raw_mode;

mod web_serving;
use web_serving::{
    build_auth_service_entry, build_client_config, validate_livekit_args, validate_web_args,
};

fn recipe_arc_for_args(
    git: &RunGit,
    fs: &std::sync::Arc<dyn tddy_fs_contract::Fs>,
    args: &Args,
) -> anyhow::Result<Arc<dyn WorkflowRecipe>> {
    let name = args
        .recipe
        .as_deref()
        .unwrap_or_else(|| crate::default_unspecified_workflow_recipe_cli_name());
    crate::recipe::disk_recipe(git, fs, name).map_err(|e| anyhow::anyhow!(e))
}

fn validate_recipe_cli(
    git: &RunGit,
    fs: &std::sync::Arc<dyn tddy_fs_contract::Fs>,
    args: &Args,
) -> anyhow::Result<()> {
    let name = args
        .recipe
        .as_deref()
        .unwrap_or_else(|| crate::default_unspecified_workflow_recipe_cli_name());
    crate::recipe::disk_recipe(git, fs, name)
        .map(|_| ())
        .map_err(|e| anyhow::anyhow!(e))
}

fn apply_recipe_from_changeset_if_needed(
    fs: &dyn tddy_fs_contract::Fs,
    args: &mut Args,
) -> anyhow::Result<()> {
    if args.recipe.is_some() {
        return Ok(());
    }
    let Some(ref session_dir) = args.session_dir else {
        return Ok(());
    };
    let cs = match tddy_core::read_changeset_on(fs, session_dir) {
        Ok(cs) => cs,
        Err(_) => return Ok(()),
    };
    if let Some(r) = cs.recipe.filter(|s| !s.trim().is_empty()) {
        log::info!(
            "apply_recipe_from_changeset_if_needed: recipe {:?} from changeset.yaml",
            r
        );
        args.recipe = Some(r);
    }
    Ok(())
}

/// TokenProvider that delegates to the host's provider. Used when the coder has API key/secret.
struct HostTokenProvider(Arc<dyn tddy_service::TokenProvider>);

impl tddy_service::TokenProvider for HostTokenProvider {
    fn generate_token(&self, room: &str, identity: &str) -> Result<String, String> {
        self.0.generate_token(room, identity)
    }
    fn ttl_seconds(&self) -> u64 {
        self.0.ttl_seconds()
    }
}

/// The token provider the coder's API credentials ask for, from `host`. Callers hold
/// `has_key_secret`, so both are set.
fn token_provider_from_args(
    args: &Args,
    host: &dyn SessionParticipantHost,
) -> anyhow::Result<HostTokenProvider> {
    host.token_provider(
        args.livekit_api_key.as_deref().unwrap(),
        args.livekit_api_secret.as_deref().unwrap(),
        PARTICIPANT_TOKEN_TTL,
    )
    .map(HostTokenProvider)
    .map_err(anyhow::Error::msg)
}

/// The join and reconnect policy the coder's LiveKit flags ask for. Callers hold `livekit_enabled`,
/// so the URL, room and identity are set.
fn participant_join_from_args(args: &Args) -> (ParticipantJoin, bool) {
    participant_join_from_cli(
        args.livekit_url.as_deref().unwrap(),
        args.livekit_room.as_deref().unwrap(),
        args.livekit_identity.as_deref().unwrap(),
        args.livekit_token.as_deref(),
        args.livekit_api_key
            .as_deref()
            .zip(args.livekit_api_secret.as_deref()),
    )
}

/// Verify tddy-tools binary is available. Required for claude, cursor, and codex agents.
/// Skips when agent is stub (uses InMemoryToolExecutor).
fn verify_tddy_tools_available(agent: &str) -> anyhow::Result<()> {
    if agent == "stub" || agent == "claude-acp" {
        return Ok(());
    }
    // Check 1: Same directory as current executable
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            if dir.join("tddy-tools").exists() {
                return Ok(());
            }
        }
    }
    // Check 2: On PATH
    match std::process::Command::new("tddy-tools")
        .arg("--help")
        .output()
    {
        Ok(output) if output.status.success() => Ok(()),
        _ => anyhow::bail!(
            "tddy-tools binary not found. Install it beside tddy-coder, or put it on PATH."
        ),
    }
}

fn assign_default_session_id(args: &mut Args) {
    if args.session_id.is_some() {
        return;
    }
    if let Some(ref sid) = args.resume_from {
        args.session_id = Some(sid.clone());
        return;
    }
    args.session_id = Some(uuid::Uuid::now_v7().to_string());
}

/// Plain stdin menu when `--agent` was omitted (single-goal mode).
fn resolve_agent_for_single_goal_plain(_args: &Args) -> anyhow::Result<String> {
    let q = crate::agent_registry_cli::builtin_backend_selection_question();
    let label = plain::read_backend_selection_plain(&q)?;
    let (agent, _) = crate::agent_registry_cli::agent_and_default_model(&label);
    verify_tddy_tools_available(&agent)?;
    Ok(agent)
}

/// Plain stdin menu when `--agent` was omitted (full workflow, no TUI).
fn resolve_agent_for_full_workflow_plain(args: &Args) -> anyhow::Result<String> {
    if let Some(ref a) = args.agent {
        return Ok(a.clone());
    }
    let q = crate::agent_registry_cli::builtin_backend_selection_question();
    let label = plain::read_backend_selection_plain(&q)?;
    let (agent, _) = crate::agent_registry_cli::agent_and_default_model(&label);
    verify_tddy_tools_available(&agent)?;
    Ok(agent)
}

/// Resolve the tddy data directory from args (CLI `--tddy-data-dir`), falling back to the
/// profile default (`tmp/.tddy` in debug, `$HOME/.tddy` in release).
/// The session type this process records for its own session: the one session type the host's
/// tool files (the built-ins plus `<tddyhome>/tools`) declare with the `tddy_coder` launch —
/// `tool`, from `tddy-coder.yaml`. Read from the declaration, never spelled here; a host whose tool
/// files do not load, or that declares no such session type or more than one, is refused.
fn declared_tool_session_type(
    fs: &dyn tddy_fs_contract::Fs,
    args: &Args,
) -> anyhow::Result<String> {
    let tools_dir = resolve_tddy_data_dir(args).join("tools");
    let registry = tddy_coding_agent_specs::CodingAgentRegistry::load(fs, &tools_dir)
        .map_err(|e| anyhow::anyhow!("load the tool files under {}: {e}", tools_dir.display()))?;
    registry
        .sole_session_type_launching(tddy_coding_agent_specs::LaunchKind::TddyCoder)
        .map(|declared| declared.session_type.clone())
        .ok_or_else(|| {
            anyhow::anyhow!(
                "the tool files under {} do not declare exactly one session type with the \
                 tddy_coder launch, so this session cannot record its session type",
                tools_dir.display()
            )
        })
}

fn resolve_tddy_data_dir(args: &Args) -> PathBuf {
    args.tddy_data_dir
        .clone()
        .or_else(tddy_core::output::default_tddy_data_dir)
        .unwrap_or_else(|| {
            let home = std::env::var("HOME").expect("HOME must be set");
            PathBuf::from(home).join(".tddy")
        })
}

/// The discovery ports a coder run reaches its specialized agents through, wired by the binary's
/// main: where the `<tddyhome>/agents` defs resolve from, and what builds a specialized agent's
/// backend from its def. The run itself names neither — its edge to `tddy-discovery` is the def
/// vocabulary in the `:api`.
#[derive(Clone)]
pub struct SpecializedAgentPorts {
    /// The resolved def set `<tddyhome>/agents` holds, plus the one the spawning daemon carried.
    pub agent_defs: Arc<dyn AgentDefSource>,
    /// What a resolved def's workflow backend is built from.
    pub backends: Arc<dyn crate::spec_backend_build::SpecializedBackendFactory>,
}

/// Resolve the specialized-agent def set for `create_workflow_backend` — `<tddyhome>/agents/*.yaml`, then
/// the def the spawning daemon resolved for us (`--agent-def-path`), which wins on a name
/// collision. There is no compiled-in def: every agent comes from a def source someone wrote (see
/// docs/ft/daemon/session-agent-roster.md § Removing the hardcoded agents).
///
/// An unreadable or malformed `--agent-def-path` fails the run: dropping it would start the session
/// as a different agent than the daemon validated, which is precisely what carrying the def exists
/// to prevent.
fn resolve_specialized_agent_defs(
    fs: &dyn tddy_fs_contract::Fs,
    args: &Args,
    agent_defs: &dyn AgentDefSource,
) -> anyhow::Result<Vec<tddy_discovery_api::api::agent_def::SpecializedAgentDef>> {
    let mut defs = agent_defs.resolve_defs_on(fs, &resolve_tddy_data_dir(args).join("agents"));
    if let Some(path) = args.agent_def_path.as_deref() {
        // The def carries the provider credential, which is why it arrives in a `0600` file rather
        // than on argv (`/proc/<pid>/cmdline` is world-readable). A parse failure names the path
        // and never the file's contents, for the same reason the JSON no longer appears on argv:
        // this message reaches logs, and the contents are a secret.
        let json = tddy_fs_contract::Fs::read_to_string(fs, path)
            .with_context(|| format!("--agent-def-path could not be read: {}", path.display()))?;
        let def: tddy_discovery_api::api::agent_def::SpecializedAgentDef =
            serde_json::from_str(&json).with_context(|| {
                format!(
                    "--agent-def-path does not hold a valid agent def: {}",
                    path.display()
                )
            })?;
        match defs.iter_mut().find(|d| d.name == def.name) {
            Some(existing) => *existing = def,
            None => defs.push(def),
        }
    }
    Ok(defs)
}

/// The backend `args` runs for `agent`, with the specialized defs and the provider route `args`
/// names applied by [`create_workflow_backend`].
fn create_backend_for_args(
    git: &RunGit,
    fs: &std::sync::Arc<dyn tddy_fs_contract::Fs>,
    args: &Args,
    agent: &str,
    specialized: &SpecializedAgentPorts,
) -> anyhow::Result<SharedBackend> {
    let tools_dir = resolve_tddy_data_dir(args).join("tools");
    create_workflow_backend(
        BackendPorts {
            git: git.program.clone(),
            fs,
            tool_host: Arc::new(tddy_actions::tool::ProcessToolHost::new(fs.clone())),
        },
        agent,
        binary_path_flags(args),
        &tools_dir,
        &resolve_specialized_agent_defs(&**fs, args, &*specialized.agent_defs)?,
        load_provider_route(&**fs, args.provider_route_path.as_deref())?,
        &*specialized.backends,
    )
}

/// The `--*-path` flags `args` carries that name a spec's binary.
fn binary_path_flags(args: &Args) -> BinaryPathFlags<'_> {
    BinaryPathFlags {
        cursor_agent: args.cursor_agent_path.as_deref(),
        codex_cli: args.codex_cli_path.as_deref(),
        codex_acp_cli: args.codex_acp_cli_path.as_deref(),
        opencode_cli: args.opencode_cli_path.as_deref(),
    }
}

/// CLI `--output-dir` when set, else `"."` (derive repo root from cwd / default sessions base).
/// Provenance recorded on this session's `agent-activity.jsonl` rows. The coder hosts tool
/// execution for tool sessions (`"coder"`) and cursor-cli sessions (`"cursor-cli"`).
fn agent_activity_source_for(agent: &str) -> &'static str {
    if agent == "cursor" {
        "cursor-cli"
    } else {
        "coder"
    }
}

fn cli_output_dir_param(args: &Args) -> PathBuf {
    args.output_dir
        .clone()
        .unwrap_or_else(|| PathBuf::from("."))
}

/// Parent directory for `{base}/sessions/<session_id>/` when allocating a new session.
fn resolve_sessions_base(args: &Args) -> PathBuf {
    args.output_dir
        .clone()
        .unwrap_or_else(|| resolve_tddy_data_dir(args))
}

/// Agent repository root stored in changeset `repo_path` / workflow `output_dir` context.
fn resolve_agent_repo_root(args: &Args) -> std::io::Result<PathBuf> {
    match &args.output_dir {
        Some(p) => Ok(p.clone()),
        None => std::env::current_dir(),
    }
}

/// The engines a run works with, all built by the binary: what builds, what makes the task
/// registries its sessions' tasks live in, and the build plugins targets lower through.
#[derive(Clone)]
pub struct RunEngines {
    pub build_engine: std::sync::Arc<dyn tddy_build_api::api::BuildEngine>,
    pub tasks_factory: std::sync::Arc<dyn tddy_task_api::api::TasksFactory>,
    pub plugins: std::sync::Arc<tddy_build_api::api::PluginRegistry>,
}

/// Shared main entry: panic hook, Ctrl+C handler, run_with_args, exit logic.
/// Use from both tddy-coder and tddy-demo binaries.
pub fn run_main(
    git: RunGit,
    fs: &std::sync::Arc<dyn tddy_fs_contract::Fs>,
    mut args: Args,
    host: ParticipantHost,
    engines: RunEngines,
    specialized: SpecializedAgentPorts,
) {
    assign_default_session_id(&mut args);

    // Initial resolve (args.tddy_data_dir set from CLI; config may override it below).
    let initial_tddy_data_dir = resolve_tddy_data_dir(&args);

    if let Err(e) = merge_session_coder_config_for_resume(&**fs, &mut args, &initial_tddy_data_dir)
    {
        eprintln!("Error: {}", e);
        std::process::exit(1);
    }

    // Re-resolve after config merge — coder-config.yaml may have provided tddy_data_dir.
    let tddy_data_dir = resolve_tddy_data_dir(&args);

    if let Err(e) = sync_session_dir_from_args(&mut args, &tddy_data_dir) {
        eprintln!("Error: {}", e);
        std::process::exit(1);
    }

    if let Err(e) = align_session_id_with_explicit_session_dir(&mut args) {
        eprintln!("Error: {}", e);
        std::process::exit(1);
    }

    if let Err(e) = apply_recipe_from_changeset_if_needed(&**fs, &mut args) {
        eprintln!("Error: {}", e);
        std::process::exit(1);
    }

    clear_goal_when_not_in_recipe_goal_ids(&git, fs, &mut args);

    if let Err(e) = apply_agent_from_changeset_if_needed(&git, fs, &mut args) {
        eprintln!("Error: {}", e);
        std::process::exit(1);
    }

    // The task source behind session actions: fresh registries from this process, one per
    // session dir, so `wait` / `stop` reuse the one `start` spawned the job on. The factory is
    // the wiring's — the CLI entry hands it in.
    tddy_core::session_actions::runtime::set_tasks_factory(std::sync::Arc::clone(
        &engines.tasks_factory,
    ));
    tddy_core::session_actions::runtime::set_action_runtime(std::sync::Arc::new(
        tddy_actions::ProcessRuntime,
    ));
    // What the relays this process hosts answer `list-actions` and `invoke-action` with.
    tddy_core::toolcall::register_session_action_engine(std::sync::Arc::new(
        tddy_core::session_actions::FsSessionActionEngine::new(fs.clone()),
    ));

    // Validate args before any stderr redirect (daemon redirects stderr to a file).
    if args.remote {
        let recipe = args.recipe.as_deref().unwrap_or("free-prompting");
        if args.goal.is_some() || recipe != "free-prompting" {
            eprintln!(
                "Error: --remote is only supported with --recipe free-prompting (no --goal). \
                Pass --recipe free-prompting to use remote-codebase mode."
            );
            std::process::exit(1);
        }

        // Dispatch to run_remote immediately — before TUI setup, logging redirect, etc.
        if let Err(e) = run_remote(&**fs, &args) {
            eprintln!("Error: {}", e);
            std::process::exit(1);
        }
        return;
    }

    if let Err(e) = validate_web_args(&args)
        .and_then(|_| validate_livekit_args(&args))
        .and_then(|_| validate_recipe_cli(&git, fs, &args))
    {
        eprintln!("Error: {}", e);
        std::process::exit(1);
    }

    let mut log_config = effective_log_config(&args);
    if args.stdio || args.acp {
        // --stdio and --acp both dedicate fd 1 to RPC framing (line-delimited RPC / ACP JSON-RPC);
        // a misconfigured `output: stdout` logger would corrupt the stream. Must run before
        // init_tddy_logger — log::set_logger only succeeds once.
        tddy_core::stdio_safety::enforce_stdio_safe_log_output(&mut log_config);
    }
    let has_file_output = tddy_core::config_has_file_output(&log_config);
    tddy_core::init_tddy_logger(fs.clone(), log_config);
    if let Some(session_dir) = session_artifact_dir_for_args(&args) {
        let logs = session_dir.join("logs");
        let _ = tddy_fs_contract::Fs::create_dir_all(&**fs, &logs);
        if !has_file_output {
            tddy_core::redirect_debug_output(fs.clone(), &logs.join("debug.log"));
        }
        log::set_max_level(log::LevelFilter::Debug);
        // Daemon runs headless (stdin/stdout/stderr = null). Redirect stderr to a real file
        // so crossterm/terminal APIs that may probe stderr work correctly (e.g. VirtualTui).
        #[cfg(unix)]
        if args.daemon {
            let _ = tddy_core::stdio_safety::redirect_fd_to_file(
                libc::STDERR_FILENO,
                &logs.join("daemon_stderr.log"),
            );
        }
        // --stdio keeps stdin/stdout live (unlike --daemon) — only stderr needs to leave the
        // terminal, so crossterm/terminal APIs still work without landing on fd 1's RPC channel.
        #[cfg(unix)]
        if args.stdio {
            let _ = tddy_core::stdio_safety::redirect_fd_to_file(
                libc::STDERR_FILENO,
                &logs.join("stdio_stderr.log"),
            );
        }
    }

    let original_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let _ = crossterm::execute!(
            std::io::stderr(),
            crossterm::terminal::LeaveAlternateScreen,
            crossterm::cursor::Show,
        );
        let _ = disable_raw_mode();
        original_hook(info);
    }));

    let shutdown = Arc::new(AtomicBool::new(false));
    let ctrlc_pressed = Arc::new(AtomicBool::new(false));
    let shutdown_for_handler = shutdown.clone();
    let ctrlc_pressed_for_handler = ctrlc_pressed.clone();

    ctrlc::set_handler(move || {
        tddy_core::kill_running_turns();
        ctrlc_pressed_for_handler.store(true, Ordering::Relaxed);
        shutdown_for_handler.store(true, Ordering::Relaxed);
        let _ = crossterm::execute!(
            std::io::stderr(),
            crossterm::terminal::LeaveAlternateScreen,
            crossterm::cursor::Show,
        );
        let _ = disable_raw_mode();
        let _ = std::io::stderr().flush();
    })
    .expect("failed to set Ctrl+C handler");

    let result = run_with_args(&git, fs, &args, shutdown, host, engines, &specialized);

    match result {
        Err(e) => {
            // Print session info on error (e.g. SIGINT) so user knows where to find the session.
            if let Some(sid) = args.session_id.as_ref() {
                if let Some(dir) = session_artifact_dir_for_args(&args) {
                    print_session_id_on_exit(sid, &dir);
                }
            }
            eprintln!("Error: {}", e);
            std::process::exit(1);
        }
        Ok(()) => {
            if ctrlc_pressed.load(Ordering::Relaxed) {
                std::process::exit(130);
            }
        }
    }
}

/// Common runtime args. Use CoderArgs or DemoArgs for CLI parsing, then convert via From.
/// session_id is set at program start (in run_main) and used across the workflow.
#[derive(Debug, Clone)]
pub struct Args {
    pub goal: Option<String>,
    /// `{TDDY_SESSIONS_DIR}/sessions/<session_id>/` — set in [`sync_session_dir_from_args`] unless `--session-dir` overrides.
    pub session_dir: Option<PathBuf>,
    /// Tddy data root (`{this}/sessions/<session_id>/`) from `--tddy-data-dir`, `-c` / session `coder-config.yaml`. Applied in [`run_main`] before path resolution.
    pub tddy_data_dir: Option<PathBuf>,
    /// Repository root for the agent and, when set, parent for `{output_dir}/sessions/<id>/` session artifacts.
    pub output_dir: Option<PathBuf>,
    pub conversation_output: Option<PathBuf>,
    pub model: Option<String>,
    pub allowed_tools: Option<Vec<String>>,
    /// Log config from YAML. When None, default_log_config is used.
    pub log: Option<tddy_core::LogConfig>,
    /// CLI override for default log level (e.g. --log-level debug).
    pub log_level: Option<log::LevelFilter>,
    /// When `None`, the user did not pass `--agent` (interactive backend selection).
    pub agent: Option<String>,
    /// File holding the full `SpecializedAgentDef` for `agent`, as JSON (`--agent-def-path`). Set
    /// by `tddy-daemon` when it resolved the name against a def source this process cannot read for
    /// itself — its model-registry assistants — so `create_workflow_backend` sees the same def the daemon
    /// validated. A path rather than the JSON itself because the def carries the provider
    /// credential, and argv is world-readable.
    pub agent_def_path: Option<PathBuf>,
    /// File holding the session's provider route (`--provider-route-path`): the account endpoint,
    /// model and key the backend's child runs on. Owner-only, written by `tddy-daemon`.
    pub provider_route_path: Option<PathBuf>,
    pub prompt: Option<String>,
    /// When Some(port), gRPC server runs alongside TUI on the given port.
    pub grpc: Option<u16>,
    /// Session ID set at program start; drives the session directory and exit output.
    pub session_id: Option<String>,
    /// Resume from existing session (session ID). Aligns `session_id` with the resumed session.
    pub resume_from: Option<String>,
    /// When true, run as headless gRPC daemon (no TUI).
    pub daemon: bool,
    /// When true, serve the remote-control surface over stdin/stdout (RPC over stdio, see
    /// `tddy-stdio`) instead of `--grpc`'s TCP socket. No local TUI is rendered — physical fd 1
    /// is dedicated to RPC framing.
    pub stdio: bool,
    /// Per-session unix socket path (set by the daemon) hosting the reverse `HostSessionService`.
    /// When present, `run_daemon` connects to it and binds the `spawn_conversation` relay handler.
    pub host_session_socket: Option<String>,
    /// When true, expose the workflow engine as a standard ACP agent over stdin/stdout (JSON-RPC
    /// Agent Client Protocol). No local TUI is rendered — physical fd 1 is the ACP channel.
    pub acp: bool,
    /// LiveKit server WebSocket URL (e.g. ws://localhost:7880)
    pub livekit_url: Option<String>,
    /// LiveKit access token for room join
    pub livekit_token: Option<String>,
    /// LiveKit room name
    pub livekit_room: Option<String>,
    /// LiveKit participant identity
    pub livekit_identity: Option<String>,
    /// LiveKit API key for token generation (mutually exclusive with --livekit-token)
    pub livekit_api_key: Option<String>,
    /// LiveKit API secret for token generation (mutually exclusive with --livekit-token)
    pub livekit_api_secret: Option<String>,
    /// Public LiveKit URL for browser clients (e.g. ws://192.168.1.10:7880). Defaults to livekit_url.
    pub livekit_public_url: Option<String>,
    /// When Some with web_bundle_path, HTTP server serves static files on this port.
    pub web_port: Option<u16>,
    /// Path to pre-built web bundle (e.g. packages/tddy-web/dist). Requires web_port.
    pub web_bundle_path: Option<PathBuf>,
    /// Host to bind web server (e.g. 127.0.0.1 or 0.0.0.0). Default: 0.0.0.0 when web server is enabled.
    pub web_host: Option<String>,
    /// Public URL for browser-facing redirects (e.g. http://192.168.1.10:8899).
    pub web_public_url: Option<String>,
    /// GitHub OAuth client ID
    pub github_client_id: Option<String>,
    /// GitHub OAuth client secret
    pub github_client_secret: Option<String>,
    /// GitHub OAuth redirect URI (default: http://localhost:{web_port}/auth/callback)
    pub github_redirect_uri: Option<String>,
    /// Use stub GitHub provider instead of real GitHub
    pub github_stub: bool,
    /// Pre-register code:user mappings for stub (e.g. "test-code:testuser")
    pub github_stub_codes: Option<String>,
    /// Enable mouse/touch mode in the TUI
    pub mouse: bool,
    /// Project ID for daemon sessions (set by tddy-daemon when spawning).
    pub project_id: Option<String>,

    /// Path to the Cursor `agent` CLI. When set, overrides `TDDY_CURSOR_AGENT` and the default `agent` on `PATH`.
    pub cursor_agent_path: Option<PathBuf>,
    /// Path to the Codex CLI. When set, overrides `TDDY_CODEX_CLI` and the default `codex` on `PATH`.
    pub codex_cli_path: Option<PathBuf>,
    /// Path to the Codex ACP stdio agent (`codex-acp`). When set, overrides `TDDY_CODEX_ACP_CLI` and sibling/`PATH` discovery.
    pub codex_acp_cli_path: Option<PathBuf>,
    /// Path to the OpenCode binary, run as `opencode acp` for the `opencode` agent. When set, overrides `TDDY_OPENCODE_CLI` and the default `opencode` on `PATH`.
    pub opencode_cli_path: Option<PathBuf>,
    /// Run `codex login` browser OAuth (not `--device-auth`), capture authorize URL, wait for completion. Requires session directory.
    pub codex_oauth_login: bool,
    /// Workflow recipe name (`tdd`, `tdd-small`, `bugfix`, `free-prompting`, `grill-me`, `review`, `merge-pr`). `None` means default `free-prompting` or recipe from changeset on resume.
    pub recipe: Option<String>,

    /// Enable remote-codebase mode. When true, native filesystem tools are excluded and the agent
    /// uses `mcp__tddy-tools__*` instead. Requires `--recipe free-prompting`.
    pub remote: bool,

    /// URL of the remote relay daemon. Required when `remote` is true.
    pub remote_daemon_url: Option<String>,

    /// Session token for the remote relay daemon.
    pub remote_session_token: Option<String>,

    /// Target daemon instance ID on the relay.
    pub remote_daemon_id: Option<String>,

    /// Orchestrating session id when this session is a child in a PR stack.
    /// Sets orchestrator_session_id on the child's changeset.
    pub work_queue_parent: Option<String>,

    /// The orchestrator's planned node this session materializes, when the surface that started it
    /// knew which one (D34). Published in the participant's `session` metadata block, which is how
    /// a PR-Stack view on another host recognizes this session as that node's child at all.
    pub work_item_id: Option<String>,

    /// Base-branch source session id for this stack child.
    /// Defaults to work_queue_parent when omitted.
    /// Sets `previous_session_id`. TODO: wire worktree integration base via spawn_chain_child_worktree.
    pub work_item_base: Option<String>,
}

/// CLI args for tddy-coder binary: agent is claude or cursor.
#[derive(Parser, Debug, Clone)]
#[command(name = "tddy-coder")]
#[command(about = "TDD-driven coder for PRD-based development workflow")]
pub struct CoderArgs {
    /// Path to YAML config file (e.g. -c config.yaml). CLI args override config values.
    #[arg(short = 'c', long = "config")]
    pub config: Option<PathBuf>,

    /// Goal to execute: plan / reproduce (recipe start), acceptance-tests, red, green, … Omit to run full workflow.
    #[arg(long, value_parser = ["plan", "reproduce", "acceptance-tests", "red", "green", "post-green-review", "demo", "evaluate", "validate", "refactor", "update-docs"])]
    pub goal: Option<String>,

    /// Session directory for plan artifacts (default: `{TDDY_SESSIONS_DIR}/sessions/<session_id>/`). Optional override (e.g. tests).
    #[arg(long = "session-dir")]
    pub session_dir: Option<PathBuf>,

    /// Tddy data directory root (default: `$HOME/.tddy` unless `TDDY_SESSIONS_DIR` is set). Also `tddy_data_dir` in YAML.
    #[arg(long = "tddy-data-dir", value_name = "DIR")]
    pub tddy_data_dir: Option<PathBuf>,

    /// Repository root for the coding agent. When set, new sessions are created under `{output_dir}/sessions/<id>/`.
    #[arg(long = "output-dir", value_name = "PATH")]
    pub output_dir: Option<PathBuf>,

    /// Write entire agent conversation (raw bytes) to file
    #[arg(long)]
    pub conversation_output: Option<PathBuf>,

    /// Model name for Claude Code CLI (e.g. sonnet)
    #[arg(short, long)]
    pub model: Option<String>,

    /// Extra tools to add to the goal's allowlist (comma-separated, e.g. "Bash(npm install)")
    #[arg(long, value_delimiter = ',')]
    pub allowed_tools: Option<Vec<String>>,

    /// Override default log level (e.g. debug, trace)
    #[arg(long, value_name = "LEVEL", value_parser = ["off", "error", "warn", "info", "debug", "trace"])]
    pub log_level: Option<String>,

    /// Agent backend: claude, claude-acp, cursor, codex, codex-acp, stub, or the name
    /// of a specialized agent def (`<tddyhome>/agents/*.yaml`, `--agent-def-path`). Omit to choose
    /// interactively at startup.
    ///
    /// Deliberately not a static `value_parser` allowlist: a def's name is only knowable once
    /// `--tddy-data-dir` and `--agent-def-path` have been parsed, which is after clap would have to
    /// validate. `create_workflow_backend` refuses an unresolvable name instead, where the whole def set is
    /// known (docs/ft/coder/specialized-subagents.md AC14).
    #[arg(long)]
    pub agent: Option<String>,

    /// File holding the full `SpecializedAgentDef` for `--agent`, as JSON. Written `0600` by
    /// `tddy-daemon` when it resolved the name against its model registry — a def source this
    /// process cannot read — so the session runs as the agent the daemon validated rather than as
    /// something else. A path, not the JSON: the def carries the provider credential, and argv is
    /// world-readable through `/proc/<pid>/cmdline`.
    #[arg(long, value_name = "PATH")]
    pub agent_def_path: Option<PathBuf>,

    /// File holding the session's provider route, as JSON (`tddy_core::provider_route_file`):
    /// what the backend's child is given to run on a model-provider account instead of its vendor.
    /// Written `0600` by `tddy-daemon`; refused when anyone else can read it. A path, not the JSON:
    /// it carries the account's key.
    #[arg(long, value_name = "PATH")]
    pub provider_route_path: Option<PathBuf>,

    /// Feature description (alternative to stdin). When set, skips interactive/piped input.
    #[arg(long)]
    pub prompt: Option<String>,

    /// Start gRPC server alongside TUI for programmatic remote control (e.g. --grpc 50052)
    #[arg(long, value_name = "PORT", default_missing_value = "50051")]
    pub grpc: Option<u16>,

    /// Run as headless gRPC daemon (systemd-friendly)
    #[arg(long)]
    pub daemon: bool,

    /// Serve the remote-control surface over stdin/stdout (RPC over stdio) instead of --grpc's
    /// TCP socket. No local TUI is rendered.
    #[arg(long)]
    pub stdio: bool,

    /// Per-session unix socket path (set by the daemon) hosting the reverse `HostSessionService`.
    /// When set, connect to it and relay `spawn_conversation` back to the daemon over it.
    #[arg(long, value_name = "PATH")]
    pub host_session_socket: Option<String>,
    /// Expose the workflow engine as a standard ACP agent (Agent Client Protocol) over
    /// stdin/stdout. No local TUI is rendered. Honors --agent, --recipe, --tddy-data-dir.
    #[arg(long)]
    pub acp: bool,

    /// LiveKit server WebSocket URL (e.g. ws://localhost:7880). Requires --livekit-token, --livekit-room, --livekit-identity.
    #[arg(long)]
    pub livekit_url: Option<String>,

    /// LiveKit access token for room join
    #[arg(long)]
    pub livekit_token: Option<String>,

    /// LiveKit room name
    #[arg(long)]
    pub livekit_room: Option<String>,

    /// LiveKit participant identity
    #[arg(long)]
    pub livekit_identity: Option<String>,

    /// LiveKit API key for token generation (mutually exclusive with --livekit-token)
    #[arg(long, env = "LIVEKIT_API_KEY")]
    pub livekit_api_key: Option<String>,

    /// LiveKit API secret for token generation (mutually exclusive with --livekit-token)
    #[arg(long, env = "LIVEKIT_API_SECRET")]
    pub livekit_api_secret: Option<String>,

    /// Public LiveKit URL for browser clients (e.g. ws://192.168.1.10:7880). Defaults to --livekit-url.
    #[arg(long)]
    pub livekit_public_url: Option<String>,

    /// Port for HTTP static file server (serves --web-bundle-path). Requires --web-bundle-path.
    #[arg(long, value_name = "PORT")]
    pub web_port: Option<u16>,

    /// Path to pre-built web bundle (e.g. packages/tddy-web/dist). Requires --web-port.
    #[arg(long)]
    pub web_bundle_path: Option<PathBuf>,

    /// Host to bind web server (e.g. 127.0.0.1 or 0.0.0.0). Default: 0.0.0.0 when web server is enabled.
    #[arg(long, value_name = "HOST")]
    pub web_host: Option<String>,

    /// Public URL for browser-facing redirects (e.g. http://192.168.1.10:8899)
    #[arg(long)]
    pub web_public_url: Option<String>,

    /// GitHub OAuth client ID
    #[arg(long, env = "GITHUB_CLIENT_ID")]
    pub github_client_id: Option<String>,

    /// GitHub OAuth client secret
    #[arg(long, env = "GITHUB_CLIENT_SECRET")]
    pub github_client_secret: Option<String>,

    /// GitHub OAuth redirect URI (default: http://localhost:{web_port}/auth/callback)
    #[arg(long)]
    pub github_redirect_uri: Option<String>,

    /// Use stub GitHub OAuth provider (for testing)
    #[arg(long)]
    pub github_stub: bool,

    /// Pre-register stub code:user mappings (e.g. "test-code:testuser")
    #[arg(long)]
    pub github_stub_codes: Option<String>,

    /// Enable mouse/touch mode in the TUI
    #[arg(long)]
    pub mouse: bool,

    /// Resume from an existing session (session ID). Used when spawned by tddy-daemon.
    #[arg(long, value_name = "SESSION_ID")]
    pub resume_from: Option<String>,

    /// Session ID for new daemon sessions. Used when spawned by tddy-daemon.
    #[arg(long, value_name = "SESSION_ID")]
    pub session_id: Option<String>,

    /// Project ID for daemon sessions. Used when spawned by tddy-daemon.
    #[arg(long, value_name = "PROJECT_ID")]
    pub project_id: Option<String>,

    /// Workflow recipe: `free-prompting` (default when omitted), or `tdd`, `tdd-small`, `bugfix`, `grill-me`, `review`, `merge-pr`. Must match [`WorkflowRecipe::name`].
    #[arg(long, value_parser = ["tdd", "tdd-small", "bugfix", "free-prompting", "grill-me", "review", "merge-pr"])]
    pub recipe: Option<String>,

    /// Path to the Cursor `agent` CLI (defaults to `agent` on `PATH`, or `TDDY_CURSOR_AGENT` if set).
    #[arg(long, value_name = "PATH")]
    pub cursor_agent_path: Option<PathBuf>,

    /// Path to the Codex CLI (defaults to `codex` on `PATH`, or `TDDY_CODEX_CLI` if set).
    #[arg(long, value_name = "PATH", env = "TDDY_CODEX_CLI")]
    pub codex_cli_path: Option<PathBuf>,

    /// Path to the Codex ACP agent binary (stdio JSON-RPC). Defaults to `codex-acp` next to the
    /// resolved `codex` binary when present, else `codex-acp` on `PATH`, or `TDDY_CODEX_ACP_CLI`.
    #[arg(long, value_name = "PATH", env = "TDDY_CODEX_ACP_CLI")]
    pub codex_acp_cli_path: Option<PathBuf>,

    /// Path to the OpenCode binary, run as `opencode acp` for the `opencode` agent. Defaults to
    /// `opencode` on `PATH`, or `TDDY_OPENCODE_CLI` if set.
    #[arg(long, value_name = "PATH", env = "TDDY_OPENCODE_CLI")]
    pub opencode_cli_path: Option<PathBuf>,

    /// Run OpenAI Codex `login` with browser OAuth (default flow, not `--device-auth`). Writes the
    /// authorize URL to `{session_dir}/codex_oauth_authorize.url` (same as Codex `exec` + `BROWSER`
    /// hook) and waits until login finishes. Requires `--session-dir` or `--session-id`.
    #[arg(long)]
    pub codex_oauth_login: bool,

    /// Enable remote-codebase mode. The real codebase is on a remote daemon; native filesystem
    /// tools are replaced by `mcp__tddy-tools__*` MCP tools. Requires `--recipe free-prompting`.
    #[arg(long)]
    pub remote: bool,

    /// URL of the remote relay daemon (e.g. `http://192.168.1.10:8765`). Required with `--remote`.
    #[arg(long, requires = "remote")]
    pub remote_daemon_url: Option<String>,

    /// Session token for authenticating with the remote relay daemon.
    #[arg(long, requires = "remote")]
    pub remote_session_token: Option<String>,

    /// Target daemon instance ID on the relay (routes tool calls to a specific peer).
    #[arg(long, requires = "remote")]
    pub remote_daemon_id: Option<String>,

    /// Orchestrating session id when this session is a child in a PR stack.
    /// Sets orchestrator_session_id on the child's changeset.
    #[arg(long)]
    pub work_queue_parent: Option<String>,

    /// The orchestrator's planned node this session materializes (D34). Published in the
    /// participant's `session` metadata block, which is how a PR-Stack view on another host
    /// recognizes this session as that node's child.
    #[arg(long)]
    pub work_item_id: Option<String>,

    /// Base-branch source session id for this stack child.
    /// Defaults to work_queue_parent when omitted.
    /// Sets `previous_session_id`. TODO: wire worktree integration base via spawn_chain_child_worktree.
    #[arg(long)]
    pub work_item_base: Option<String>,
}

/// CLI args for tddy-demo binary: agent is stub only.
#[derive(Parser, Debug, Clone)]
#[command(name = "tddy-demo")]
#[command(about = "Same app as tddy-coder with StubBackend (identical TUI, CLI, workflow)")]
pub struct DemoArgs {
    /// Path to YAML config file (e.g. -c config.yaml). CLI args override config values.
    #[arg(short = 'c', long = "config")]
    pub config: Option<PathBuf>,

    /// Goal to execute: plan / reproduce, acceptance-tests, … Omit to run full workflow.
    #[arg(long, value_parser = ["plan", "reproduce", "acceptance-tests", "red", "green", "post-green-review", "demo", "evaluate", "validate", "refactor", "update-docs"])]
    pub goal: Option<String>,

    /// Session directory for plan artifacts (default: `{TDDY_SESSIONS_DIR}/sessions/<session_id>/`). Optional override (e.g. tests).
    #[arg(long = "session-dir")]
    pub session_dir: Option<PathBuf>,

    /// Tddy data directory root (default: `$HOME/.tddy` unless `TDDY_SESSIONS_DIR` is set). Also `tddy_data_dir` in YAML.
    #[arg(long = "tddy-data-dir", value_name = "DIR")]
    pub tddy_data_dir: Option<PathBuf>,

    /// Write entire agent conversation (raw bytes) to file
    #[arg(long)]
    pub conversation_output: Option<PathBuf>,

    /// Model name for Claude Code CLI (e.g. sonnet)
    #[arg(short, long)]
    pub model: Option<String>,

    /// Extra tools to add to the goal's allowlist (comma-separated, e.g. "Bash(npm install)")
    #[arg(long, value_delimiter = ',')]
    pub allowed_tools: Option<Vec<String>>,

    /// Override default log level (e.g. debug, trace)
    #[arg(long, value_name = "LEVEL", value_parser = ["off", "error", "warn", "info", "debug", "trace"])]
    pub log_level: Option<String>,

    /// Agent backend: stub only. Omit defaults to stub (no interactive menu in tddy-demo).
    #[arg(long, value_parser = ["stub"])]
    pub agent: Option<String>,

    /// Feature description (alternative to stdin). When set, skips interactive/piped input.
    #[arg(long)]
    pub prompt: Option<String>,

    /// Start gRPC server alongside TUI for programmatic remote control (e.g. --grpc 50052)
    #[arg(long, value_name = "PORT", default_missing_value = "50051")]
    pub grpc: Option<u16>,

    /// Run as headless gRPC daemon (systemd-friendly)
    #[arg(long)]
    pub daemon: bool,

    /// Serve the remote-control surface over stdin/stdout (RPC over stdio) instead of --grpc's
    /// TCP socket. No local TUI is rendered.
    #[arg(long)]
    pub stdio: bool,

    /// Per-session unix socket path (set by the daemon) hosting the reverse `HostSessionService`.
    /// When set, connect to it and relay `spawn_conversation` back to the daemon over it.
    #[arg(long, value_name = "PATH")]
    pub host_session_socket: Option<String>,

    /// LiveKit WebSocket URL for terminal streaming (e.g. ws://127.0.0.1:7880)
    #[arg(long)]
    pub livekit_url: Option<String>,

    /// LiveKit JWT token for server participant
    #[arg(long)]
    pub livekit_token: Option<String>,

    /// LiveKit room name
    #[arg(long)]
    pub livekit_room: Option<String>,

    /// LiveKit participant identity (server)
    #[arg(long)]
    pub livekit_identity: Option<String>,

    /// LiveKit API key for token generation (mutually exclusive with --livekit-token)
    #[arg(long, env = "LIVEKIT_API_KEY")]
    pub livekit_api_key: Option<String>,

    /// LiveKit API secret for token generation (mutually exclusive with --livekit-token)
    #[arg(long, env = "LIVEKIT_API_SECRET")]
    pub livekit_api_secret: Option<String>,

    /// Public LiveKit URL for browser clients (e.g. ws://192.168.1.10:7880). Defaults to --livekit-url.
    #[arg(long)]
    pub livekit_public_url: Option<String>,

    /// Port for HTTP static file server (serves --web-bundle-path). Requires --web-bundle-path.
    #[arg(long, value_name = "PORT")]
    pub web_port: Option<u16>,

    /// Path to pre-built web bundle (e.g. packages/tddy-web/dist). Requires --web-port.
    #[arg(long)]
    pub web_bundle_path: Option<PathBuf>,

    /// Host to bind web server (e.g. 127.0.0.1 or 0.0.0.0). Default: 0.0.0.0 when web server is enabled.
    #[arg(long, value_name = "HOST")]
    pub web_host: Option<String>,

    /// Public URL for browser-facing redirects (e.g. http://192.168.1.10:8899)
    #[arg(long)]
    pub web_public_url: Option<String>,

    /// GitHub OAuth client ID
    #[arg(long, env = "GITHUB_CLIENT_ID")]
    pub github_client_id: Option<String>,

    /// GitHub OAuth client secret
    #[arg(long, env = "GITHUB_CLIENT_SECRET")]
    pub github_client_secret: Option<String>,

    /// GitHub OAuth redirect URI (default: http://localhost:{web_port}/auth/callback)
    #[arg(long)]
    pub github_redirect_uri: Option<String>,

    /// Use stub GitHub OAuth provider (for testing)
    #[arg(long)]
    pub github_stub: bool,

    /// Pre-register stub code:user mappings (e.g. "test-code:testuser")
    #[arg(long)]
    pub github_stub_codes: Option<String>,

    /// Enable mouse/touch mode in the TUI
    #[arg(long)]
    pub mouse: bool,

    /// Resume from an existing session (session ID). Used when spawned by tddy-daemon.
    #[arg(long, value_name = "SESSION_ID")]
    pub resume_from: Option<String>,

    /// Session ID for new daemon sessions. Used when spawned by tddy-daemon.
    #[arg(long, value_name = "SESSION_ID")]
    pub session_id: Option<String>,

    /// Project ID for daemon sessions. Used when spawned by tddy-daemon.
    #[arg(long, value_name = "PROJECT_ID")]
    pub project_id: Option<String>,

    /// Workflow recipe: `free-prompting` (default when omitted), or `tdd`, `tdd-small`, `bugfix`, `grill-me`, `review`, `merge-pr`.
    #[arg(long, value_parser = ["tdd", "tdd-small", "bugfix", "free-prompting", "grill-me", "review", "merge-pr"])]
    pub recipe: Option<String>,
}

fn is_debug_mode(args: &Args) -> bool {
    if let Some(level) = args.log_level {
        return level >= log::LevelFilter::Debug;
    }
    args.log
        .as_ref()
        .is_some_and(|c| c.default.level >= log::LevelFilter::Debug)
}

fn effective_log_config(args: &Args) -> tddy_core::LogConfig {
    let level_override = args.log_level;
    let mut config = args
        .log
        .clone()
        .unwrap_or_else(|| tddy_core::default_log_config(level_override, None));
    if let Some(level) = level_override {
        config.default.level = level;
    }
    config
}

fn parse_log_level(s: Option<&str>) -> Option<log::LevelFilter> {
    s.and_then(|s| {
        s.parse::<log::LevelFilter>()
            .ok()
            .or_else(|| match s.to_lowercase().as_str() {
                "off" => Some(log::LevelFilter::Off),
                "error" => Some(log::LevelFilter::Error),
                "warn" => Some(log::LevelFilter::Warn),
                "info" => Some(log::LevelFilter::Info),
                "debug" => Some(log::LevelFilter::Debug),
                "trace" => Some(log::LevelFilter::Trace),
                _ => None,
            })
    })
}

impl From<CoderArgs> for Args {
    fn from(a: CoderArgs) -> Args {
        Args {
            goal: a.goal,
            session_dir: a.session_dir,
            tddy_data_dir: a.tddy_data_dir,
            output_dir: a.output_dir,
            conversation_output: a.conversation_output,
            model: a.model,
            allowed_tools: a.allowed_tools,
            log: None,
            log_level: parse_log_level(a.log_level.as_deref()),
            agent: a.agent,
            agent_def_path: a.agent_def_path,
            provider_route_path: a.provider_route_path,
            prompt: a.prompt,
            grpc: a.grpc,
            session_id: a.session_id,
            resume_from: a.resume_from,
            daemon: a.daemon,
            stdio: a.stdio,
            host_session_socket: a.host_session_socket,
            acp: a.acp,
            livekit_url: a.livekit_url,
            livekit_token: a.livekit_token,
            livekit_room: a.livekit_room,
            livekit_identity: a.livekit_identity,
            livekit_api_key: a.livekit_api_key,
            livekit_api_secret: a.livekit_api_secret,
            livekit_public_url: a.livekit_public_url,
            web_port: a.web_port,
            web_bundle_path: a.web_bundle_path.clone(),
            web_host: a.web_host.clone(),
            web_public_url: a.web_public_url,
            github_client_id: a.github_client_id,
            github_client_secret: a.github_client_secret,
            github_redirect_uri: a.github_redirect_uri,
            github_stub: a.github_stub,
            github_stub_codes: a.github_stub_codes,
            mouse: a.mouse,
            project_id: a.project_id,
            cursor_agent_path: a.cursor_agent_path,
            codex_cli_path: a.codex_cli_path,
            codex_acp_cli_path: a.codex_acp_cli_path,
            opencode_cli_path: a.opencode_cli_path,
            codex_oauth_login: a.codex_oauth_login,
            recipe: a.recipe,
            remote: a.remote,
            remote_daemon_url: a.remote_daemon_url,
            remote_session_token: a.remote_session_token,
            remote_daemon_id: a.remote_daemon_id,
            work_queue_parent: a.work_queue_parent,
            work_item_id: a.work_item_id,
            work_item_base: a.work_item_base,
        }
    }
}

impl From<DemoArgs> for Args {
    fn from(a: DemoArgs) -> Args {
        Args {
            goal: a.goal,
            session_dir: a.session_dir,
            tddy_data_dir: a.tddy_data_dir,
            output_dir: None,
            conversation_output: a.conversation_output,
            model: a.model,
            allowed_tools: a.allowed_tools,
            log: None,
            log_level: parse_log_level(a.log_level.as_deref()),
            agent: a.agent.or(Some("stub".to_string())),
            agent_def_path: None,
            provider_route_path: None,
            prompt: a.prompt,
            grpc: a.grpc,
            session_id: a.session_id,
            resume_from: a.resume_from,
            daemon: a.daemon,
            stdio: a.stdio,
            host_session_socket: a.host_session_socket,
            acp: false,
            livekit_url: a.livekit_url,
            livekit_token: a.livekit_token,
            livekit_room: a.livekit_room,
            livekit_identity: a.livekit_identity,
            livekit_api_key: a.livekit_api_key,
            livekit_api_secret: a.livekit_api_secret,
            livekit_public_url: a.livekit_public_url,
            web_port: a.web_port,
            web_bundle_path: a.web_bundle_path.clone(),
            web_host: a.web_host.clone(),
            web_public_url: a.web_public_url,
            github_client_id: a.github_client_id,
            github_client_secret: a.github_client_secret,
            github_redirect_uri: a.github_redirect_uri,
            github_stub: a.github_stub,
            github_stub_codes: a.github_stub_codes,
            mouse: a.mouse,
            project_id: a.project_id,
            cursor_agent_path: None,
            codex_cli_path: None,
            codex_acp_cli_path: None,
            opencode_cli_path: None,
            codex_oauth_login: false,
            recipe: a.recipe,
            remote: false,
            remote_daemon_url: None,
            remote_session_token: None,
            remote_daemon_id: None,
            work_queue_parent: None,
            work_item_id: None,
            work_item_base: None,
        }
    }
}

/// Run OpenAI Codex `login` with browser OAuth (default flow, not `--device-auth`).
fn run_codex_oauth_login(
    fs: &std::sync::Arc<dyn tddy_fs_contract::Fs>,
    args: &Args,
) -> anyhow::Result<()> {
    let session_dir = session_artifact_dir_for_args(args).context(
        "--codex-oauth-login requires --session-dir or --session-id so the artifact directory is known",
    )?;
    let codex_bin = resolve_codex_binary(args.codex_cli_path.as_deref());
    let url_file = session_dir.join(tddy_core::CODEX_OAUTH_AUTHORIZE_URL_FILENAME);
    eprintln!("Codex browser OAuth login (OpenAI). This is not `--device-auth`.");
    eprintln!(
        "Authorize URL file (web UI / LiveKit poller): {}",
        url_file.display()
    );
    eprintln!(
        "Complete sign-in in a browser on this host; Codex listens on localhost for the callback until finished or interrupted."
    );
    let mut child = tddy_core::spawn_codex_oauth_login_on(fs.clone(), &codex_bin, &session_dir)
        .map_err(|e| anyhow::anyhow!("{}", e))?;
    let status = child.wait().context("wait on codex login")?;
    if !status.success() {
        anyhow::bail!("codex login exited with status {:?}", status.code());
    }
    eprintln!("codex login completed successfully.");
    Ok(())
}

/// Main entry point. Run the workflow with the given args.
pub fn run_with_args(
    git: &RunGit,
    fs: &std::sync::Arc<dyn tddy_fs_contract::Fs>,
    args: &Args,
    shutdown: Arc<AtomicBool>,
    host: ParticipantHost,
    engines: RunEngines,
    specialized: &SpecializedAgentPorts,
) -> anyhow::Result<()> {
    let ports = RunPorts { git, fs };
    validate_web_args(args)?;
    validate_livekit_args(args)?;
    validate_recipe_cli(git, fs, args)?;
    if args.codex_oauth_login {
        return run_codex_oauth_login(fs, args);
    }
    if let Some(ref a) = args.agent {
        verify_tddy_tools_available(a)?;
    }
    if args.daemon {
        return run_daemon(git, fs, args, shutdown, host, engines, specialized);
    }
    if args.acp {
        return run_acp_agent(git, fs, args, shutdown, specialized);
    }
    if args.goal.is_none() {
        // --stdio dedicates real stdin/stdout to RPC framing — never a TTY in practice, but must
        // still route to run_full_workflow_tui (which serves stdio RPC instead of rendering a
        // TUI when args.stdio is set), not the plain-mode fallback that reads stdin directly.
        let use_tui =
            args.stdio || should_run_tui(io::stdin().is_terminal(), io::stderr().is_terminal());
        if use_tui {
            return run_full_workflow_tui(git, fs, args, shutdown, host, engines, specialized);
        }
        return run_full_workflow_plain(git, fs, args, shutdown, specialized);
    }

    let resolved_agent = match &args.agent {
        Some(a) => a.clone(),
        None => resolve_agent_for_single_goal_plain(args)?,
    };

    log::debug!(
        "[tddy-coder] goal: {}, agent: {}, model: {}",
        args.goal.as_deref().unwrap_or("(none)"),
        resolved_agent,
        args.model.as_deref().unwrap_or("(default)")
    );

    let backend = create_backend_for_args(git, fs, args, &resolved_agent, specialized)?;

    if args.goal.as_deref() == Some("acceptance-tests") {
        let session_dir = args.session_dir.as_ref().context("session directory")?;
        let conv = resolve_log_defaults(fs, args, session_dir);
        let ctx = build_goal_context(
            &**fs,
            args,
            Some(session_dir),
            &conv,
            &resolved_agent,
            |_| {},
        );
        return run_goal_plain(
            ports,
            args,
            backend,
            "acceptance-tests",
            ctx,
            true,
            &shutdown,
        );
    }

    if args.goal.as_deref() == Some("green") {
        let session_dir = args.session_dir.as_ref().context("session directory")?;
        let conv = resolve_log_defaults(fs, args, session_dir);
        let ctx = build_goal_context(
            &**fs,
            args,
            Some(session_dir),
            &conv,
            &resolved_agent,
            |c| {
                c.insert("run_optional_step_x".to_string(), serde_json::json!(false));
            },
        );
        return run_goal_plain(ports, args, backend, "green", ctx, true, &shutdown);
    }

    if args.goal.as_deref() == Some("evaluate") {
        let session_dir = args.session_dir.as_ref().context("session directory")?;
        let conv = resolve_log_defaults(fs, args, session_dir);
        let ctx = build_goal_context(
            &**fs,
            args,
            Some(session_dir),
            &conv,
            &resolved_agent,
            |_| {},
        );
        return run_goal_plain(ports, args, backend, "evaluate", ctx, true, &shutdown);
    }

    if args.goal.as_deref() == Some("demo") {
        let session_dir = args.session_dir.as_ref().context("session directory")?;
        let conv = resolve_log_defaults(fs, args, session_dir);
        let ctx = build_goal_context(
            &**fs,
            args,
            Some(session_dir),
            &conv,
            &resolved_agent,
            |_| {},
        );
        return run_goal_plain(ports, args, backend, "demo", ctx, true, &shutdown);
    }

    if args.goal.as_deref() == Some("red") {
        let session_dir = args.session_dir.as_ref().context("session directory")?;
        let conv = resolve_log_defaults(fs, args, session_dir);
        let ctx = build_goal_context(
            &**fs,
            args,
            Some(session_dir),
            &conv,
            &resolved_agent,
            |_| {},
        );
        return run_goal_plain(ports, args, backend, "red", ctx, true, &shutdown);
    }

    if args.goal.as_deref() == Some("validate") {
        let session_dir = args.session_dir.as_ref().context("session directory")?;
        let conv = resolve_log_defaults(fs, args, session_dir);
        let ctx = build_goal_context(
            &**fs,
            args,
            Some(session_dir),
            &conv,
            &resolved_agent,
            |_| {},
        );
        return run_goal_plain(ports, args, backend, "validate", ctx, true, &shutdown);
    }

    if args.goal.as_deref() == Some("refactor") {
        let session_dir = args.session_dir.as_ref().context("session directory")?;
        let conv = resolve_log_defaults(fs, args, session_dir);
        let ctx = build_goal_context(
            &**fs,
            args,
            Some(session_dir),
            &conv,
            &resolved_agent,
            |_| {},
        );
        return run_goal_plain(ports, args, backend, "refactor", ctx, true, &shutdown);
    }

    if args.goal.as_deref() == Some("update-docs") {
        let session_dir = args.session_dir.as_ref().context("session directory")?;
        let conv = resolve_log_defaults(fs, args, session_dir);
        let ctx = build_goal_context(
            &**fs,
            args,
            Some(session_dir),
            &conv,
            &resolved_agent,
            |_| {},
        );
        return run_goal_plain(ports, args, backend, "update-docs", ctx, true, &shutdown);
    }

    let recipe = recipe_arc_for_args(git, fs, args)?;
    let start_goal_id = recipe.start_goal();
    let start_g = start_goal_id.as_str();
    let goal_arg = args.goal.as_deref();
    let tdd_explicit_plan = recipe.name() == "tdd" && goal_arg == Some("plan");
    if goal_arg != Some(start_g) && !tdd_explicit_plan {
        anyhow::bail!(
            "unsupported goal: {} (expected `{}` for recipe `{}`{})",
            goal_arg.unwrap_or("(none)"),
            start_g,
            recipe.name(),
            if recipe.name() == "tdd" {
                ", or `plan` to skip the interview step"
            } else {
                ""
            }
        );
    }
    let goal_to_run = if tdd_explicit_plan { "plan" } else { start_g };

    let input = read_feature_input(args).context("read feature description")?;
    let input = input.trim().to_string();
    if input.is_empty() {
        anyhow::bail!("empty feature description");
    }

    let base = resolve_sessions_base(args);
    let session_dir = if let Some(ref sid) = args.session_id {
        tddy_core::output::create_session_dir_with_id_on(&**fs, &base, sid)
    } else {
        tddy_core::output::create_session_dir_in_on(&**fs, &base)
    }
    .context("create session dir")?;
    let output_dir_for_ctx = resolve_agent_repo_root(args).context("resolve agent repo root")?;

    let init_cs = tddy_core::changeset::Changeset {
        initial_prompt: Some(input.clone()),
        repo_path: Some(output_dir_for_ctx.display().to_string()),
        recipe: Some(
            args.recipe
                .as_deref()
                .unwrap_or_else(|| crate::default_unspecified_workflow_recipe_cli_name())
                .to_string(),
        ),
        orchestrator_session_id: args.work_queue_parent.clone(),
        ..tddy_core::changeset::Changeset::default()
    };
    tddy_core::changeset::write_changeset_on(&**fs, &session_dir, &init_cs)
        .map_err(|e| anyhow::anyhow!("write changeset: {}", e))?;
    tddy_core::write_initial_tool_session_metadata_on(
        &**fs,
        &session_dir,
        tddy_core::InitialToolSessionMetadataOpts {
            project_id: args.project_id.clone().unwrap_or_default(),
            repo_path: Some(output_dir_for_ctx.display().to_string()),
            pid: Some(std::process::id()),
            tool: std::env::args().next(),
            livekit_room: None,
            previous_session_id: args.work_item_base.clone(),
            session_type: Some(declared_tool_session_type(&**fs, args)?),
            model: None,

            activity_status: None,
            hook_token: None,
            sandbox: None,
            agent: Some(resolved_agent.clone()),
            recipe: args.recipe.clone(),
        },
    )
    .map_err(|e| anyhow::anyhow!("write session metadata: {}", e))?;

    let conv = resolve_log_defaults(fs, args, &session_dir);
    let ctx = build_goal_context(&**fs, args, None, &conv, &resolved_agent, |c| {
        c.insert("feature_input".to_string(), serde_json::json!(input));
        c.insert(
            "output_dir".to_string(),
            serde_json::to_value(output_dir_for_ctx).unwrap(),
        );
        c.insert(
            "session_dir".to_string(),
            serde_json::to_value(session_dir.clone()).unwrap(),
        );
    });
    run_goal_plain(ports, args, backend, goal_to_run, ctx, true, &shutdown)
}

/// Resolves paths for the LiveKit Virtual TUI branch inside [`run_daemon`].
///
/// `tddy_data_dir` is the same root as [`tddy_core::output::tddy_data_dir_path`]
/// (`$HOME/.tddy` or `TDDY_SESSIONS_DIR`): session artifacts live under
/// `{tddy_data_dir}/sessions/<id>/`.
///
/// Returns `(agent_working_dir, session_artifact_dir, session_dir_for_presenter)`:
/// - **agent_working_dir** — repository root for the coding agent (`InvokeRequest::working_dir`).
/// - **session_artifact_dir** — directory for session files (`PRD.md`, `changeset.yaml`, metadata,
///   logs).
/// - **session_dir_for_presenter** — `Some(artifact dir)` for both new and resumed sessions so the
///   workflow reuses the same tree as `.session.yaml` under `{tddy_data_dir}/sessions/<id>/`.
fn livekit_daemon_workflow_paths(
    fs: &dyn tddy_fs_contract::Fs,
    tddy_data_dir: &Path,
    resume_from: Option<&str>,
    session_id: Option<&str>,
) -> (PathBuf, PathBuf, Option<PathBuf>) {
    let session_artifact_dir = resume_from
        .or(session_id)
        .map(|id| tddy_data_dir.join(SESSIONS_SUBDIR).join(id))
        .unwrap_or_else(|| {
            tddy_data_dir
                .join(SESSIONS_SUBDIR)
                .join("tddy-daemon-session")
        });

    let agent_working_dir = if resume_from.is_some() {
        read_session_metadata_on(fs, &session_artifact_dir)
            .ok()
            .and_then(|m| m.repo_path)
            .filter(|s| !s.trim().is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")))
    } else {
        std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
    };

    let session_dir_for_presenter = Some(session_artifact_dir.clone());
    (
        agent_working_dir,
        session_artifact_dir,
        session_dir_for_presenter,
    )
}

/// Run as headless gRPC daemon. Serves GetSession and ListSessions; blocks until shutdown.
/// When LiveKit args are present, also joins the room as a participant serving RPC over the data channel.
/// Serve the workflow engine as a standard ACP agent over stdio (`--acp`).
///
/// Honors `--agent` (coding backend), `--recipe` (workflow), and `--tddy-data-dir` (session root).
/// No TUI is rendered: physical fd 1 is the JSON-RPC channel.
fn run_acp_agent(
    git: &RunGit,
    fs: &std::sync::Arc<dyn tddy_fs_contract::Fs>,
    args: &Args,
    shutdown: Arc<AtomicBool>,
    specialized: &SpecializedAgentPorts,
) -> anyhow::Result<()> {
    let agent_str = args.agent.as_deref().unwrap_or("claude").to_string();
    let backend = create_backend_for_args(git, fs, args, &agent_str, specialized)?;
    let recipe = recipe_arc_for_args(git, fs, args)?;
    let data_dir = resolve_tddy_data_dir(args);
    crate::acp_agent::run_acp(fs, backend, recipe, data_dir, shutdown)
}

/// Populate the per-session catalog (`<session_dir>/catalog.db`) with the repo's action manifests
/// and auto-discovered `BUILD.yaml` build targets, on a detached background thread with its own
/// runtime. Fire-and-forget: failures are logged, not propagated.
///
/// Deliberately runs the [`tddy_session_catalog::PopulateCatalogTask`] on a local registry
/// **without** registering the catalog in the process-global map — this coder flow only *writes*
/// the catalog for later reads; it does not serve `list-actions` from it yet, so it leaves no
/// live pool behind once the scan commits.
fn spawn_session_catalog_populate(
    fs: &std::sync::Arc<dyn tddy_fs_contract::Fs>,
    session_dir: std::path::PathBuf,
    repo_root: Option<std::path::PathBuf>,
    tddy_data_dir: std::path::PathBuf,
    session_id: String,
    tasks_factory: std::sync::Arc<dyn tddy_task_api::api::TasksFactory>,
) {
    let fs = fs.clone();
    std::thread::spawn(move || {
        let rt = match tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
        {
            Ok(rt) => rt,
            Err(e) => {
                log::warn!(target: "tddy_coder::run", "session catalog populate: runtime build failed: {e}");
                return;
            }
        };
        rt.block_on(async move {
            let db_path = tddy_session_catalog::read::catalog_db_path(&session_dir);
            let pool = match tddy_session_catalog::store::open_pool(&db_path).await {
                Ok(pool) => pool,
                Err(e) => {
                    log::warn!(target: "tddy_coder::run", "session catalog populate: open failed: {e}");
                    return;
                }
            };
            let task = tddy_session_catalog::PopulateCatalogTask {
                actions: std::sync::Arc::new(
                    tddy_core::session_actions::FsActionSummaryLister::new(fs.clone()),
                ),
                pool,
                session_dir,
                repo_root,
                tddy_data_dir,
                build_provider: tddy_session_catalog::build_catalog_provider(),
            };
            let tasks = tasks_factory.new_tasks();
            let handle = tasks
                .spawn_with(
                    Box::new(task),
                    tddy_task_api::api::TaskSpec {
                        kind: tddy_session_catalog::populate::POPULATE_TASK_KIND.to_string(),
                        session_id: session_id.clone(),
                        ..tddy_task_api::api::TaskSpec::default()
                    },
                )
                .await;
            // Keep this thread's runtime alive until the scan commits `catalog.db`.
            let mut status = handle.status_watch();
            let _ = status.wait_for(tddy_task_api::api::TaskStatus::is_terminal).await;
        });
    });
}

fn run_daemon(
    git: &RunGit,
    fs: &std::sync::Arc<dyn tddy_fs_contract::Fs>,
    args: &Args,
    shutdown: Arc<AtomicBool>,
    host: ParticipantHost,
    engines: RunEngines,
    specialized: &SpecializedAgentPorts,
) -> anyhow::Result<()> {
    let RunEngines {
        build_engine,
        tasks_factory,
        plugins,
    } = engines;
    // Logger is already initialized in `run_main` with `effective_log_config(args)`.
    // Do not call `init_tddy_logger` again: `log::set_logger` only succeeds once; a second
    // init would skip `set_max_level` and can leave FILE_OUTPUTS / routing inconsistent.

    let tddy_data_dir = resolve_tddy_data_dir(args);
    let sessions_root = tddy_data_dir.join(tddy_core::output::SESSIONS_SUBDIR);
    tddy_fs_contract::Fs::create_dir_all(&**fs, &sessions_root)
        .context("create sessions base dir")?;

    let port = args.grpc.unwrap_or(50051);
    // When spawned with `--stdio` (grill-me tool sessions), the daemon hosts a reverse
    // `HostSessionService` over our stdin/stdout so we can relay `spawn_conversation` back to it.
    // The toolcall listener that owns the relay handler is created below, before the tokio runtime
    // that sets up the stdio endpoint — so the endpoint's client is handed over via this slot.
    let agent_str = args.agent.as_deref().unwrap_or("claude");
    if args.agent.is_none() {
        verify_tddy_tools_available(agent_str)?;
    }
    let backend = create_backend_for_args(git, fs, args, agent_str, specialized)?;
    let has_token = args.livekit_token.is_some();
    let has_key_secret = args.livekit_api_key.is_some() && args.livekit_api_secret.is_some();
    let livekit_enabled = args.livekit_url.is_some()
        && (has_token || has_key_secret)
        && args.livekit_room.is_some()
        && args.livekit_identity.is_some();

    // This process is always spawned for one specific, already-created session (`--session-id`,
    // by `ConnectionService.StartSession`/`run_with_args`, which already wrote `changeset.yaml`
    // with `recipe` set). The browser's PR-Stack Chat Screen sends `SubmitFeatureInput` as its
    // first message; the Presenter created below (the single source of truth, bound to this
    // session) serves the chat stream `tddy.v1.TddyRemote/Stream` over both gRPC and LiveKit via
    // its `connect_view` `view_factory`.
    // Set inside the `livekit_enabled` block below (where the toolcall listener is created) and read
    // later in the async serve block by the session participant's tool executor, which relays
    // non-engine Inspector tool invocations over this socket.
    let mut toolcall_socket_path_for_exec: Option<std::path::PathBuf> = None;
    #[allow(clippy::type_complexity)]
    let (view_factory, presenter_observer, presenter_intent_tx, presenter_event_tx): (
        Option<Arc<dyn Fn() -> Option<tddy_core::ViewConnection> + Send + Sync>>,
        Option<tddy_service::PresenterObserverService>,
        Option<std::sync::mpsc::Sender<tddy_core::UserIntent>>,
        Option<tokio::sync::broadcast::Sender<tddy_core::PresenterEvent>>,
    ) = if livekit_enabled {
        let (event_tx, _) = tokio::sync::broadcast::channel(256);
        let presenter_observer = tddy_service::PresenterObserverService::new(event_tx.clone());
        // The presenter channel the session participant taps once the tokio runtime is up.
        let presenter_event_tx = event_tx.clone();
        let (intent_tx, intent_rx) = std::sync::mpsc::channel();
        let presenter_intent_tx = intent_tx.clone();
        let mut presenter = Presenter::new(
            agent_str,
            args.model
                .as_deref()
                .unwrap_or_else(|| crate::agent_registry_cli::default_model_for_agent(agent_str)),
            recipe_arc_for_args(git, fs, args)?,
            tddy_data_dir.clone(),
            workflow_host(fs.clone()),
        )
        .with_broadcast(event_tx)
        .with_intent_sender(intent_tx)
        .with_recipe_resolver({
            let recipe_git = git.clone();
            let fs = fs.clone();
            Arc::new(move |name: &str| crate::recipe::disk_recipe(&recipe_git, &fs, name))
        });
        let (agent_working_dir, session_artifact_dir, session_dir) = livekit_daemon_workflow_paths(
            &**fs,
            &tddy_data_dir,
            args.resume_from.as_deref(),
            args.session_id.as_deref(),
        );
        let _ = tddy_fs_contract::Fs::create_dir_all(&**fs, &session_artifact_dir);
        let logs = session_artifact_dir.join("logs");
        let _ = tddy_fs_contract::Fs::create_dir_all(&**fs, &logs);
        tddy_core::toolcall::set_toolcall_log_dir(fs.clone(), &logs);
        tddy_session_catalog::register_build_catalog_provider(tddy_bsp::build_catalog_provider(
            build_engine.clone(),
            plugins.clone(),
        ));
        // Populate `<session_dir>/catalog.db` in the background (written for later reads).
        spawn_session_catalog_populate(
            fs,
            session_artifact_dir.clone(),
            std::env::current_dir().ok(),
            resolve_tddy_data_dir(args),
            args.session_id.clone().unwrap_or_default(),
            std::sync::Arc::clone(&tasks_factory),
        );
        // Capture the agent's own tool calls into this session's `agent-activity.jsonl` and
        // broadcast them (served live by the coder participant's `StreamSessionActivity`). The
        // coder — not the daemon — executes tools for tool / cursor-cli sessions.
        // The worktree is the checkout the agent edits — the same one this session's
        // `SessionConnectionService` and tool executor are given below — so a record can name the
        // commit it ran upon and the files it declared.
        presenter.set_agent_activity_context(
            session_artifact_dir.clone(),
            Some(agent_working_dir.clone()),
            agent_activity_source_for(agent_str),
            std::sync::Arc::new(tddy_core::git_head::FsHeadReader::new(fs.clone())),
        );

        // When the daemon gave us a `--host-session-socket`, bind the relays that forward the
        // agent's `spawn_conversation` and `github-token` requests to it, naming this session. Without
        // it nothing is bound: the plain listener rejects the first and refuses the second. The
        // prompt flag is derived from the same fact, so the PR tools are advertised exactly when a
        // call to them can succeed.
        let tool_host = crate::tool_host_wiring::ToolHostHandlers::from_flags(
            args.host_session_socket.as_deref(),
            args.session_id.as_deref(),
        )
        .with_github_source(
            std::env::var(tddy_toolcall_api::api::github_source::GITHUB_SOURCE_ENV)
                .ok()
                .as_deref(),
        );
        presenter.set_github_pr_tools_available(tool_host.github_pr_tools_available());
        let (toolcall_socket_path, tool_call_rx) =
            match tddy_core::toolcall::start_toolcall_listener_with_handlers(
                fs.clone(),
                Some(session_artifact_dir.clone()),
                std::env::current_dir().ok(),
                tddy_data_dir.clone(),
                tool_host.into_listener_handlers(),
            ) {
                Ok((path, rx)) => (Some(path), Some(rx)),
                Err(_) => (None, None),
            };
        // Captured for the session participant's tool executor (declared at fn scope above), which
        // relays non-engine Inspector tool invocations over this socket; `toolcall_socket_path`
        // itself is moved into the workflow below.
        toolcall_socket_path_for_exec = toolcall_socket_path.clone();

        tddy_core::write_initial_tool_session_metadata_on(
            &**fs,
            &session_artifact_dir,
            tddy_core::InitialToolSessionMetadataOpts {
                project_id: args.project_id.clone().unwrap_or_default(),
                repo_path: std::env::current_dir()
                    .ok()
                    .map(|p| p.display().to_string()),
                pid: Some(std::process::id()),
                tool: std::env::args().next(),
                livekit_room: args.livekit_room.clone(),
                previous_session_id: args.work_item_base.clone(),
                session_type: Some(declared_tool_session_type(&**fs, args)?),
                model: None,

                activity_status: None,
                hook_token: None,
                sandbox: None,
                agent: args.agent.clone(),
                recipe: args.recipe.clone(),
            },
        )
        .map_err(|e| anyhow::anyhow!("write session metadata: {}", e))?;
        // New daemon sessions must not use a placeholder prompt: stdin is /dev/null from the
        // parent spawner, so the workflow must block on `answer_rx` until the user submits
        // feature text via Virtual TUI / LiveKit (SubmitFeatureInput) or Telegram `/submit-feature`
        // (PresenterIntent gRPC). A placeholder skips that and jumps straight into plan / first clarification.
        //
        // Load `initial_prompt` from `changeset.yaml` in this session dir (e.g. written by Telegram
        // before spawn) so it matches the same path as `tddy_data_dir_path()` / `TDDY_SESSIONS_DIR`.
        let initial_prompt = read_changeset_on(&**fs, &session_artifact_dir)
            .ok()
            .and_then(|cs| cs.initial_prompt)
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        presenter.start_workflow(
            backend,
            agent_working_dir,
            session_dir,
            initial_prompt,
            None,
            None,
            false,
            args.session_id.clone(),
            toolcall_socket_path,
            tool_call_rx,
        );
        let presenter = Arc::new(Mutex::new(presenter));
        let presenter_for_factory = presenter.clone();
        let factory: Arc<dyn Fn() -> Option<tddy_core::ViewConnection> + Send + Sync> =
            Arc::new(move || {
                presenter_for_factory
                    .lock()
                    .ok()
                    .and_then(|p| p.connect_view())
            });
        let shutdown_for_thread = shutdown.clone();
        let presenter_for_thread = presenter.clone();
        std::thread::spawn(move || loop {
            if shutdown_for_thread.load(Ordering::Relaxed) {
                break;
            }
            while let Ok(intent) = intent_rx.try_recv() {
                if let Ok(mut p) = presenter_for_thread.lock() {
                    p.handle_intent(intent);
                }
            }
            if let Ok(mut p) = presenter_for_thread.lock() {
                p.poll_tool_calls();
                p.poll_workflow();
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        });
        (
            Some(factory),
            Some(presenter_observer),
            Some(presenter_intent_tx),
            Some(presenter_event_tx),
        )
    } else {
        (None, None, None, None)
    };

    let rt = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .context("create tokio runtime")?;

    rt.block_on(async {
        let addr: std::net::SocketAddr = ([0, 0, 0, 0], port).into();
        let listener = tokio::net::TcpListener::bind(addr)
            .await
            .with_context(|| format!("bind gRPC port {addr}"))?;
        // The bound address, not `port`: `--grpc 0` asks the kernel for a free port.
        log::info!(
            "tddy-coder daemon listening on {}",
            listener.local_addr().context("read bound gRPC address")?
        );

        // The chat stream (`tddy.v1.TddyRemote/Stream`) is served by the Presenter — the single
        // source of truth — via its `connect_view` `view_factory`, on both the gRPC port (here)
        // and LiveKit (livekit_entries below). Present only when a presenter exists (livekit/session
        // mode); a bare daemon without a presenter simply does not expose the chat stream.
        let mut grpc_router = tonic::transport::Server::builder().add_optional_service(
            view_factory.clone().map(|factory| {
                tddy_service::gen::tddy_remote_server::TddyRemoteServer::new(
                    tddy_service::TddyRemoteService::with_view_factory(factory),
                )
            }),
        );
        if let (Some(observer), Some(intent_tx_grpc)) = (presenter_observer, presenter_intent_tx) {
            grpc_router = grpc_router.add_service(
                tddy_service::gen::presenter_observer_server::PresenterObserverServer::new(
                    observer,
                ),
            );
            let intent_svc = tddy_service::PresenterIntentService::new(intent_tx_grpc);
            grpc_router = grpc_router.add_service(
                tddy_service::gen::presenter_intent_server::PresenterIntentServer::new(intent_svc),
            );
        }
        if let Some(ref factory) = view_factory {
            grpc_router = grpc_router.add_service(
                tddy_service::tonic_terminal::terminal_service_server::TerminalServiceServer::new(
                    tddy_service::TerminalServiceVirtualTui::new(Arc::new(
                        tddy_tui::PresenterVirtualTuis::new(fs.clone(), factory.clone(), args.mouse),
                    )),
                ),
            );
        }
        let server = grpc_router
            .serve_with_incoming(tokio_stream::wrappers::TcpListenerStream::new(listener));

        if let (Some(web_port), Some(ref web_bundle_path)) = (args.web_port, &args.web_bundle_path)
        {
            let path = web_bundle_path.clone();
            let web_host = args.web_host.as_deref().unwrap_or("0.0.0.0").to_string();
            let rpc_router = if has_key_secret {
                let token_provider = token_provider_from_args(args, host.as_ref())?;
                // Unauthenticated on purpose. A session coder holds no session-token signer —
                // `build_auth_service_entry` gives it an *unsigned* `AuthServiceImpl` — so it can
                // verify no `session_token`, and an authenticator here would refuse every caller
                // and leave `--web-port` unable to open its own terminal. Reachability of this
                // port is the authorization: it is the coder's own web surface, opened by whoever
                // launched the process with these LiveKit credentials. The `daemon-*` identity
                // refusal is enforced inside the service, so it applies here regardless.
                let token_service_impl =
                    tddy_service::TokenServiceImpl::unauthenticated(token_provider);
                let token_server = tddy_service::TokenServiceServer::new(token_service_impl);
                let echo_server =
                    tddy_service::EchoServiceServer::new(tddy_service::EchoServiceImpl);
                let mut entries = vec![
                    tddy_rpc::ServiceEntry {
                        name: "test.EchoService",
                        service: std::sync::Arc::new(echo_server)
                            as std::sync::Arc<dyn tddy_rpc::RpcService>,
                    },
                    tddy_rpc::ServiceEntry {
                        name: "token.TokenService",
                        service: std::sync::Arc::new(token_server)
                            as std::sync::Arc<dyn tddy_rpc::RpcService>,
                    },
                ];
                if let Some(auth_entry) = build_auth_service_entry(args) {
                    entries.push(auth_entry);
                }
                let names: Vec<&str> = entries.iter().map(|e| e.name).collect();
                entries.push(tddy_service::reflection_entry_from(&names));
                let multi = tddy_rpc::MultiRpcService::new(entries);
                Some(tddy_connectrpc::connect_router(tddy_rpc::RpcBridge::new(
                    multi,
                )))
            } else {
                let echo_server =
                    tddy_service::EchoServiceServer::new(tddy_service::EchoServiceImpl);
                let mut entries = vec![tddy_rpc::ServiceEntry {
                    name: "test.EchoService",
                    service: std::sync::Arc::new(echo_server)
                        as std::sync::Arc<dyn tddy_rpc::RpcService>,
                }];
                if let Some(auth_entry) = build_auth_service_entry(args) {
                    entries.push(auth_entry);
                }
                let names: Vec<&str> = entries.iter().map(|e| e.name).collect();
                entries.push(tddy_service::reflection_entry_from(&names));
                let multi = tddy_rpc::MultiRpcService::new(entries);
                Some(tddy_connectrpc::connect_router(tddy_rpc::RpcBridge::new(
                    multi,
                )))
            };
            let client_config = build_client_config(args);
            tokio::spawn(async move {
                if let Err(e) = crate::web_server::serve_web_bundle(
                    &web_host,
                    web_port,
                    path,
                    rpc_router,
                    Some(client_config),
                )
                .await
                {
                    log::error!("Web server error: {}", e);
                }
            });
        }

        if livekit_enabled {
            let (agent_working_dir, session_artifact_dir, _) = livekit_daemon_workflow_paths(&**fs,
                &tddy_data_dir,
                args.resume_from.as_deref(),
                args.session_id.as_deref(),
            );
            let codex_oauth_watch =
                Some(session_artifact_dir.join(tddy_core::CODEX_OAUTH_AUTHORIZE_URL_FILENAME));
            let shutdown_clone = shutdown.clone();
            let factory = view_factory
                .clone()
                .expect("factory set when livekit_enabled");
            let (terminal_service, metadata_tx, metadata_rx) =
                terminal_and_codex_oauth_for_livekit(fs, factory, args.mouse);
            // Session-scoped ConnectionService served from the coder's own participant identity
            // (`daemon-{instanceId}-{sessionId}`) — the web routes ListExecTools / ExecuteTool /
            // ClaimTerminalControl / ListSessionToolCalls here. Delete/signal stay daemon-direct.
            // FIXME(2026-07-12-fast-session-change): wire `tools` to the real exec tool catalog and
            // `executor` to the coder tool engine.
            // Tap the workflow state machine onto the `session` metadata block: every
            // `PresenterEvent` transition is mapped into `SessionMetadata` and published on
            // `metadata_tx`, so the web Inspector / Sessions drawer sees live goal/state/agent/model
            // without polling. Seeded with CLI-known values so the first publish (before any event)
            // already advertises agent/model/recipe/repo_path.
            let metadata_seed = crate::session_participant::SessionMetadataSeed {
                agent: agent_str.to_string(),
                model: args
                    .model
                    .as_deref()
                    .unwrap_or_else(|| crate::agent_registry_cli::default_model_for_agent(agent_str))
                    .to_string(),
                recipe: args
                    .recipe
                    .clone()
                    .unwrap_or_else(|| "free-prompting".to_string()),
                repo_path: std::env::current_dir()
                    .map(|p| p.to_string_lossy().into_owned())
                    .unwrap_or_default(),
                // The stack association, seeded from what started this session. It is what a
                // PR-Stack view on another host joins this session's synthesized row onto its
                // planned node with — presence is the only cross-host signal it has (D37).
                session_id: args.session_id.clone().unwrap_or_default(),
                orchestrator_session_id: args.work_queue_parent.clone().unwrap_or_default(),
                work_item_id: args.work_item_id.clone().unwrap_or_default(),
                // The branch is read from the changeset the session start just wrote rather than
                // from git: it is the branch this session *owns*, which is the one a planned node
                // records, and a detached or later-switched HEAD would answer a different question.
                //
                // An unreadable changeset is warned about rather than swallowed: a truncated
                // `.session.yaml` is a failure this repo has hit before, and with the branch empty
                // the PR-stack join silently falls through to its weakest leg (branch ownership)
                // for a session that in fact owns one.
                branch: match tddy_core::read_changeset_on(&**fs, &session_artifact_dir) {
                    Ok(cs) => cs.branch.unwrap_or_default(),
                    Err(e) => {
                        log::warn!(
                            "could not read {} to learn this session's branch ({e}); its participant will advertise none, so a PR-Stack view cannot join it to its planned node by branch",
                            session_artifact_dir.display()
                        );
                        String::new()
                    }
                },
            };
            if let Some(event_tx) = presenter_event_tx.clone() {
                let _metadata_tap_handle = crate::session_participant::spawn_session_metadata_tap(
                    event_tx.subscribe(),
                    metadata_tx,
                    metadata_seed,
                );
                // Keep the question the workflow is waiting on where `ReadSessionActivity` reads it.
                let _pending_question_handle =
                    crate::session_participant::pending_question::spawn_pending_question_recorder(fs.clone(),
                        event_tx.subscribe(),
                        session_artifact_dir.clone(),
                    );
                // Persist the coder's presenter events into this session's own ACP transcript
                // (`acp-transcript.jsonl`), served read-only by `StreamAcpReplay`.
                let _acp_transcript_handle =
                    crate::session_participant::spawn_acp_transcript_writer(fs.clone(),
                        event_tx.subscribe(),
                        session_artifact_dir.clone(),
                    );
            }
            let session_connection_svc = crate::session_participant::SessionConnectionService {
                fs: fs.clone(),
                session_id: args.session_id.clone().unwrap_or_default(),
                session_token: args.livekit_token.clone().unwrap_or_default(),
                tool_calls_path: session_artifact_dir.join("tool-calls.jsonl"),
                tools: crate::session_participant::coder_session_tool_catalog_full(),
                executor: std::sync::Arc::new(
                    crate::session_participant::CoderSessionToolExecutor {
                        fs: fs.clone(),
                        worktree_root: agent_working_dir.clone(),
                        tasks: tasks_factory.new_tasks(),
                        session_id: args.session_id.clone().unwrap_or_default(),
                        toolcall_socket_path: toolcall_socket_path_for_exec.clone(),
                        session_dir: session_artifact_dir.clone(),
                    },
                ),
                worktree: agent_working_dir.clone(),
                terminal_manager: std::sync::Arc::new(
                    crate::session_participant::terminal_manager::TerminalManager::new(
                        tasks_factory.new_tasks(),
                    ),
                ),
                agent_activity_dir: session_artifact_dir.clone(),
                presenter_events: presenter_event_tx.clone(),
            };
            // Transport-specific base services; the Presenter view-adapters (`TddyRemote` **and** the
            // ACP mirror `AcpService`) + reflection are mounted by `session_view_adapter_surface` so
            // this LiveKit surface can never diverge from the other transports on which services the
            // PR-Stack Chat Screen can reach (the exact bug that left `AcpService` unregistered here).
            let mut livekit_base = vec![
                tddy_rpc::ServiceEntry {
                    name: "terminal.TerminalService",
                    service: std::sync::Arc::new(tddy_service::TerminalServiceServer::new(
                        terminal_service,
                    )) as std::sync::Arc<dyn tddy_rpc::RpcService>,
                },
                tddy_rpc::ServiceEntry {
                    name: tddy_service::LoopbackTunnelServiceServer::<
                        tddy_service::LoopbackTunnelServiceImpl,
                    >::NAME,
                    service: std::sync::Arc::new(tddy_service::LoopbackTunnelServiceServer::new(
                        tddy_service::LoopbackTunnelServiceImpl,
                    )) as std::sync::Arc<dyn tddy_rpc::RpcService>,
                },
            ];
            // The session's three coordinates — `the pre-unbundle monolithic RPC coordinate`,
            // `terminal_session.TerminalSessionService` and `activity.ActivityService` — over one
            // service object, so a terminal started on either is the same terminal, and the activity
            // this session reports is the activity it replays.
            livekit_base.extend(crate::session_participant::session_service_entries(
                session_connection_svc,
            ));
            // BSP-shaped build server for this session's worktree. Session-scoped like the
            // connection service; reads the same `<session_dir>/catalog.db` and repo root the
            // catalog populate above uses. Reflection over this surface picks it up automatically
            // (`session_view_adapter_surface` derives names from these entries).
            livekit_base.push(tddy_rpc::ServiceEntry {
                name: tddy_service::BspServiceServer::<tddy_bsp::BspServiceImpl>::NAME,
                service: std::sync::Arc::new(tddy_service::BspServiceServer::new(
                    tddy_bsp::BspServiceImpl::new(tddy_bsp::BspServiceDeps {
                        fs: fs.clone(),
                        engine: build_engine.clone(),
                        registry: plugins.clone(),
                        session_dir: session_artifact_dir.clone(),
                        repo_root: std::env::current_dir()
                            .unwrap_or_else(|_| std::path::PathBuf::from(".")),
                        tddy_data_dir: tddy_data_dir.clone(),
                        tasks: std::sync::Arc::clone(&tasks_factory),
                        catalogs: std::sync::Arc::new(tddy_session_catalog::SqliteSessionCatalogs),
                        actions: std::sync::Arc::new(
                            tddy_core::session_actions::FsActionSummaryLister::new(fs.clone()),
                        ),
                    }),
                )) as std::sync::Arc<dyn tddy_rpc::RpcService>,
            });
            let livekit_multi = tddy_service::session_view_adapter_surface(
                livekit_base,
                view_factory
                    .clone()
                    .expect("view_factory present when livekit_enabled"),
            );
            let (join, reconnect) = participant_join_from_args(args);
            let host = host.clone();
            tokio::spawn(serve_until_ended(
                host,
                join,
                livekit_multi,
                ParticipantOptions {
                    metadata: Some(metadata_rx),
                    codex_oauth_watch,
                    projects_registry_dir: None,
                    reconnect,
                    shutdown: shutdown_clone,
                },
            ));
        }

        let shutdown_fut = async {
            while !shutdown.load(Ordering::Relaxed) {
                tokio::time::sleep(tokio::time::Duration::from_millis(100)).await;
            }
        };

        tokio::select! {
            res = server => res.context("gRPC server error")?,
            _ = shutdown_fut => {}
        }

        Ok(())
    })
}

/// Print session id and plan dir to stderr on program exit.
fn print_session_info_on_exit(session_dir: &Path) {
    let mut err = io::stderr().lock();
    let _ = write_session_hint_from_dir(&mut err, session_dir);
    let _ = err.flush();
}

/// Print session id and session dir path (uses startup session_id when only the id is known).
fn print_session_id_on_exit(session_id: &str, session_dir: &Path) {
    let mut err = io::stderr().lock();
    let _ = write_session_hint_stderr(&mut err, session_id, session_dir);
    let _ = err.flush();
}

fn write_session_hint_from_dir<W: Write>(w: &mut W, session_dir: &Path) -> io::Result<()> {
    let session_id = session_dir
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| session_dir.display().to_string());
    write_session_hint_stderr(w, &session_id, session_dir)
}

fn write_session_hint_stderr<W: Write>(
    w: &mut W,
    session_id: &str,
    session_dir: &Path,
) -> io::Result<()> {
    writeln!(w, "Session: {}", session_id)?;
    writeln!(w, "Session dir: {}", session_dir.display())?;
    Ok(())
}

/// After the TUI exits, print workflow outcome and (when known) session directory on stderr.
fn write_post_tui_workflow_exit<Wo: Write, We: Write>(
    workflow_result: Option<Result<tddy_core::WorkflowCompletePayload, String>>,
    args: &Args,
    stdout: &mut Wo,
    stderr: &mut We,
) -> io::Result<()> {
    if let Some(result) = workflow_result {
        match &result {
            Ok(payload) => {
                writeln!(stdout, "{}", payload.summary)?;
                if let Some(ref session_dir) = payload.session_dir {
                    write_session_hint_from_dir(stderr, session_dir)?;
                }
            }
            Err(e) => {
                writeln!(stderr, "Workflow error: {}", e)?;
                if let Some(sid) = args.session_id.as_ref() {
                    let dir = session_artifact_dir_for_args(args)
                        .unwrap_or_else(|| PathBuf::from("(session dir not created)"));
                    write_session_hint_stderr(stderr, sid, &dir)?;
                }
            }
        }
    } else if let Some(sid) = args.session_id.as_ref() {
        let dir = session_artifact_dir_for_args(args)
            .unwrap_or_else(|| PathBuf::from("(session dir not created)"));
        write_session_hint_stderr(stderr, sid, &dir)?;
    }
    stdout.flush()?;
    stderr.flush()?;
    Ok(())
}

/// Compute session dir path from args (base/sessions/{session_id}/).
/// Uses [`resolve_tddy_data_dir`] so the same resolution order as `run_main` applies.
fn session_dir_path(args: &Args) -> Option<PathBuf> {
    let sid = args.session_id.as_deref()?;
    let base = resolve_tddy_data_dir(args);
    Some(base.join(tddy_core::output::SESSIONS_SUBDIR).join(sid))
}

/// Session artifact root: explicit [`Args::session_dir`] if set, else [`session_dir_path`].
fn session_artifact_dir_for_args(args: &Args) -> Option<PathBuf> {
    args.session_dir.clone().or_else(|| session_dir_path(args))
}

/// When `--session-dir` is set, set [`Args::session_id`] to its final path segment when valid, so
/// logging, exit messages, and `sessions/<id>/` layout stay consistent (no extra UUID directory).
fn align_session_id_with_explicit_session_dir(args: &mut Args) -> anyhow::Result<()> {
    let Some(ref dir) = args.session_dir else {
        return Ok(());
    };
    let Some(name) = dir.file_name().and_then(|n| n.to_str()) else {
        return Ok(());
    };
    if tddy_core::validate_session_id_segment(name).is_ok() {
        args.session_id = Some(name.to_string());
    }
    Ok(())
}

/// Sets [`Args::session_dir`] to `{tddy_data_dir}/sessions/<session_id>/` when not overridden by `--session-dir` or config.
fn sync_session_dir_from_args(args: &mut Args, tddy_data_dir: &Path) -> anyhow::Result<()> {
    if args.session_dir.is_some() {
        return Ok(());
    }
    let sid = args
        .session_id
        .as_deref()
        .ok_or_else(|| anyhow::anyhow!("internal: session_id missing"))?;
    args.session_dir = Some(
        tddy_data_dir
            .join(tddy_core::output::SESSIONS_SUBDIR)
            .join(sid),
    );
    Ok(())
}

/// Merges [`crate::config::SESSION_CODER_CONFIG_FILE`] from the session directory when
/// [`Args::resume_from`] is set. Uses the same YAML schema and merge rules as `-c` / [`crate::config::merge_config_into_args`].
pub fn merge_session_coder_config_for_resume(
    fs: &dyn tddy_fs_contract::Fs,
    args: &mut Args,
    tddy_data_dir: &Path,
) -> anyhow::Result<()> {
    let Some(ref sid) = args.resume_from else {
        return Ok(());
    };
    let dir = tddy_data_dir
        .join(tddy_core::output::SESSIONS_SUBDIR)
        .join(sid);
    merge_session_coder_config_from_dir(fs, args, &dir)
}

fn merge_session_coder_config_from_dir(
    fs: &dyn tddy_fs_contract::Fs,
    args: &mut Args,
    session_dir: &Path,
) -> anyhow::Result<()> {
    let path = session_dir.join(crate::config::SESSION_CODER_CONFIG_FILE);
    if !path.is_file() {
        return Ok(());
    }
    let config = crate::config::load_config(fs, &path)?;
    crate::config::merge_config_into_args(args, config);
    Ok(())
}

/// Session or global `coder-config.yaml` may set `goal: plan` from a TDD-oriented template.
/// When the selected recipe uses another start goal (e.g. bugfix → `analyze`), that stale `goal`
/// forces single-goal routing and fails before any task runs (`unsupported goal`).
///
/// Clears [`Args::goal`] when it is neither the recipe start goal nor one of [`WorkflowRecipe::goal_ids`].
fn clear_goal_when_not_in_recipe_goal_ids(
    git: &RunGit,
    fs: &std::sync::Arc<dyn tddy_fs_contract::Fs>,
    args: &mut Args,
) {
    let recipe_name = args
        .recipe
        .as_deref()
        .unwrap_or_else(|| crate::default_unspecified_workflow_recipe_cli_name());
    let Ok(recipe) = crate::recipe::disk_recipe(git, fs, recipe_name) else {
        return;
    };
    let Some(ref g) = args.goal else {
        return;
    };
    if recipe.start_goal().as_str() == g.as_str() {
        return;
    }
    let known = recipe
        .goal_ids()
        .iter()
        .any(|gid| gid.as_str() == g.as_str());
    if !known {
        log::info!(
            "clearing config goal {:?}: not a goal id for recipe {:?}",
            g,
            recipe.name()
        );
        args.goal = None;
    }
}

/// When the session dir has `changeset.yaml` with session entries, sets `agent` from
/// [`tddy_core::resolve_agent_from_changeset`] if the CLI left the default `claude`.
fn apply_agent_from_changeset_if_needed(
    git: &RunGit,
    fs: &std::sync::Arc<dyn tddy_fs_contract::Fs>,
    args: &mut Args,
) -> anyhow::Result<()> {
    if args.agent.as_deref().is_some_and(|a| a != "claude") {
        return Ok(());
    }
    let Some(ref session_dir) = args.session_dir else {
        return Ok(());
    };
    let cs = match tddy_core::read_changeset_on(&**fs, session_dir) {
        Ok(cs) => cs,
        Err(_) => return Ok(()),
    };
    let recipe_name = cs
        .recipe
        .as_deref()
        .unwrap_or_else(|| crate::default_unspecified_workflow_recipe_cli_name());
    let recipe =
        crate::recipe::disk_recipe(git, fs, recipe_name).map_err(|e| anyhow::anyhow!(e))?;
    let start_goal_id = recipe.start_goal();
    if let Some(agent) = tddy_core::resolve_agent_from_changeset(&cs, start_goal_id.as_str()) {
        args.agent = Some(agent);
    }
    Ok(())
}

#[cfg(test)]
mod create_workflow_backend_specialized_agent_tests {
    //! Unit tests: `create_workflow_backend` building a backend from a resolved `SpecializedAgentDef` —
    //! the def being the whole configuration, with no literal and no flag able to override it.
    //!
    //! Feature: docs/ft/coder/specialized-subagents.md (criteria 13-14)
    //! Changeset: docs/dev/1-WIP/specialized-subagents.md
    //!
    //! Unit tests: `create_workflow_backend` building a backend from a resolved `SpecializedAgentDef` —
    //! the def being the whole configuration, with no literal and no flag able to override it.
    //!
    //! Feature: docs/ft/coder/specialized-subagents.md (criteria 13-14)
    //! Changeset: docs/dev/1-WIP/specialized-subagents.md
    //!
    //! The backend factory is the port's fake: it records the def it is asked to build and hands
    //! out a backend echoing that def's configuration. The real backend's wire behavior — the
    //! endpoint dialled, the credential header, the multi-turn loop — is the implementation's,
    //! tested in `tddy-discovery`.

    use super::{create_workflow_backend, BackendPorts, BinaryPathFlags, SharedBackend};
    use std::path::{Path, PathBuf};
    use std::sync::{Arc, Mutex};
    use tddy_core::backend::{CodingBackend, InvokeRequest, InvokeResponse};
    use tddy_discovery_api::api::agent_def::SpecializedAgentDef;
    use tddy_workspace_bins::git_stub::git_program;

    /// The backend factory's fake: records every def it is asked to build and hands out a backend
    /// echoing that def's configuration.
    #[derive(Default)]
    struct RecordingBackends {
        handed_over: Mutex<Vec<SpecializedAgentDef>>,
    }

    impl RecordingBackends {
        fn handed_over(&self) -> Vec<SpecializedAgentDef> {
            self.handed_over.lock().unwrap().clone()
        }
    }

    impl crate::spec_backend_build::SpecializedBackendFactory for RecordingBackends {
        fn backend_from_def(
            &self,
            def: &SpecializedAgentDef,
            _fs: Arc<dyn tddy_fs_contract::Fs>,
        ) -> SharedBackend {
            self.handed_over.lock().unwrap().push(def.clone());
            SharedBackend::from_arc(Arc::new(DefEchoBackend { def: def.clone() }))
        }
    }

    /// A workflow backend that answers with the def it was built from — one string naming the
    /// endpoint, model and credential the def carried.
    struct DefEchoBackend {
        def: SpecializedAgentDef,
    }

    #[async_trait::async_trait]
    impl CodingBackend for DefEchoBackend {
        fn name(&self) -> &str {
            &self.def.name
        }

        async fn invoke(
            &self,
            _request: InvokeRequest,
        ) -> Result<InvokeResponse, tddy_core::BackendError> {
            Ok(InvokeResponse {
                output: format!(
                    "{} {} {}",
                    self.def.base_url,
                    self.def.model,
                    self.def.api_key.as_deref().unwrap_or("no-credential")
                ),
                exit_code: 0,
                session_id: None,
                questions: Vec::new(),
                raw_stream: None,
                stderr: None,
            })
        }
    }

    /// `create_workflow_backend` builds its backend from the resolved `SpecializedAgentDef` — the
    /// def is the whole configuration, so the backend built is that def's own. A hardcoded default
    /// here would mean a session talking to an endpoint the operator never named while reporting
    /// the def's name.
    #[tokio::test]
    async fn create_backend_builds_a_backend_from_the_resolved_defs_model_and_base_url() {
        // Given — a resolved def pointing at a provider, and the factory its backend is built
        // through
        let backends = RecordingBackends::default();
        let def = SpecializedAgentDef {
            name: "explorer".to_string(),
            label: None,
            model: "a-locally-served-model".to_string(),
            base_url: "http://127.0.0.1:11434".to_string(),
            api_key: None,
            system_prompt: None,
            system_prompt_path: None,
            tools: vec![],
            max_turns: 4,
            replaces: vec![],
            usage_notes: None,
        };

        // When
        let backend = create_workflow_backend(
            BackendPorts {
                git: git_program(),
                fs: &tddy_fs_testing::disk_fs(),
                tool_host: std::sync::Arc::new(tddy_actions::tool::ProcessToolHost::new(
                    std::sync::Arc::new(tddy_fs_testing::DiskFs),
                )),
            },
            "explorer",
            BinaryPathFlags::default(),
            std::path::Path::new("/nonexistent/tools"),
            std::slice::from_ref(&def),
            None,
            &backends,
        )
        .expect("the resolved def must build a backend");
        let result = backend
            .invoke(InvokeRequest {
                prompt: "Where is the entry point?".to_string(),
                ..InvokeRequest::default()
            })
            .await;

        // Then — the built backend answers, and it is the resolved def's own configuration
        assert!(
            result.is_ok(),
            "the built backend must answer; got: {:?}",
            result.err()
        );
        assert_eq!(
            backends.handed_over(),
            vec![def],
            "create_workflow_backend must build the resolved def's own base_url and model"
        );
    }

    /// The def a registry assistant projects onto carries its provider's credential. A backend
    /// built from that def without the key reaches a cloud provider and 401s on every call, which
    /// looks to the operator like a broken assistant rather than a missing header.
    #[tokio::test]
    async fn create_backend_authenticates_with_the_credential_the_resolved_def_carries() {
        // Given — a def on a provider that requires a bearer token
        let backends = RecordingBackends::default();
        let def = SpecializedAgentDef {
            name: "repo-explorer".to_string(),
            label: None,
            model: "accounts/fireworks/models/kimi-k2".to_string(),
            base_url: "https://api.fireworks.ai".to_string(),
            api_key: Some("fw-live-secret".to_string()),
            system_prompt: None,
            system_prompt_path: None,
            tools: vec![],
            max_turns: 4,
            replaces: vec![],
            usage_notes: None,
        };

        // When
        create_workflow_backend(
            BackendPorts {
                git: git_program(),
                fs: &tddy_fs_testing::disk_fs(),
                tool_host: std::sync::Arc::new(tddy_actions::tool::ProcessToolHost::new(
                    std::sync::Arc::new(tddy_fs_testing::DiskFs),
                )),
            },
            "repo-explorer",
            BinaryPathFlags::default(),
            std::path::Path::new("/nonexistent/tools"),
            std::slice::from_ref(&def),
            None,
            &backends,
        )
        .expect("the resolved def must build a backend")
        .invoke(InvokeRequest {
            prompt: "Where is the entry point?".to_string(),
            ..InvokeRequest::default()
        })
        .await
        .expect("the built backend must answer");

        // Then — the credential the def carries is what the backend is built from
        assert_eq!(
            backends.handed_over(),
            vec![def],
            "the def's credential must reach the backend"
        );
    }

    /// `--agent <name>` accepts any name present in the resolved specialized-agent def set, and
    /// the backend it builds reports *that def's* name — not a literal every specialized agent
    /// would share, and not a silent fall-through to the default Claude backend.
    #[tokio::test]
    async fn create_backend_builds_any_resolved_agent_and_reports_its_own_name() {
        // Given — an operator-defined def, beside another, so selection is by name
        let backends = RecordingBackends::default();
        let def = SpecializedAgentDef {
            name: "my-explorer".to_string(),
            label: None,
            model: "qwen2.5-coder:7b".to_string(),
            base_url: "http://127.0.0.1:1".to_string(),
            api_key: None,
            system_prompt: None,
            system_prompt_path: None,
            tools: vec![],
            max_turns: 4,
            replaces: vec![],
            usage_notes: None,
        };
        let other = SpecializedAgentDef {
            name: "other-explorer".to_string(),
            ..def.clone()
        };

        // When
        let backend = create_workflow_backend(
            BackendPorts {
                git: git_program(),
                fs: &tddy_fs_testing::disk_fs(),
                tool_host: std::sync::Arc::new(tddy_actions::tool::ProcessToolHost::new(
                    std::sync::Arc::new(tddy_fs_testing::DiskFs),
                )),
            },
            "my-explorer",
            BinaryPathFlags::default(),
            std::path::Path::new("/nonexistent/tools"),
            &[other, def.clone()],
            None,
            &backends,
        )
        .expect("a resolved def name must build a backend");

        // Then
        assert_eq!(
            backend.name(),
            "my-explorer",
            "create_workflow_backend must build the named def's own backend, reporting that def's name"
        );
        assert_eq!(
            backends.handed_over(),
            vec![def],
            "the backend must be built from the def the name resolved to"
        );
    }
    #[test]
    fn an_agent_that_is_neither_a_backend_nor_a_resolved_def_is_refused() {
        // Given — the name a registry assistant would have, with no def carried for it
        let defs: Vec<SpecializedAgentDef> = Vec::new();
        let backends = RecordingBackends::default();

        // When
        let error = create_workflow_backend(
            BackendPorts {
                git: git_program(),
                fs: &tddy_fs_testing::disk_fs(),
                tool_host: std::sync::Arc::new(tddy_actions::tool::ProcessToolHost::new(
                    std::sync::Arc::new(tddy_fs_testing::DiskFs),
                )),
            },
            "repo-explorer",
            BinaryPathFlags::default(),
            std::path::Path::new("/nonexistent/tools"),
            &defs,
            None,
            &backends,
        )
        .expect_err("an unresolvable agent must not silently become Claude");

        // Then
        assert_eq!(
            error.to_string(),
            "unknown agent \"repo-explorer\": no coding agent of that id can run a workflow turn \
             on this host. Known agents: claude, claude-acp, codex, codex-acp, cursor, opencode, \
             oz, stub"
        );
    }

    /// A host that knows nothing of the real machine: its `PATH` is one directory holding an
    /// executable stub `claude` and `tddy-tools`, and it has no environment.
    struct AHostWithStubAgentTools {
        bin: tempfile::TempDir,
    }

    impl AHostWithStubAgentTools {
        fn new() -> Self {
            let bin = tempfile::tempdir().expect("stub bin dir");
            for name in ["claude", "tddy-tools"] {
                let path = bin.path().join(name);
                tddy_fs_testing::Fs::write(&tddy_fs_testing::DiskFs, &path, b"#!/bin/sh\nexit 0\n")
                    .expect("stub binary");
                tddy_fs_testing::Fs::set_mode(&tddy_fs_testing::DiskFs, &path, 0o755)
                    .expect("stub binary mode");
            }
            Self { bin }
        }
    }

    impl tddy_actions_contract::ToolHost for AHostWithStubAgentTools {
        fn env_var(&self, _name: &str) -> Option<String> {
            None
        }

        fn path_dirs(&self) -> Vec<PathBuf> {
            vec![self.bin.path().to_path_buf()]
        }

        fn is_executable_file(&self, path: &Path) -> bool {
            use std::os::unix::fs::PermissionsExt;
            std::fs::metadata(path)
                .is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
        }

        fn canonicalize(&self, path: &Path) -> std::io::Result<PathBuf> {
            std::fs::canonicalize(path)
        }
    }

    #[test]
    fn the_default_claude_backend_is_still_selectable_by_name() {
        // Given — a host whose `claude` and `tddy-tools` are stubs, so nothing of this machine's
        // installed tools is consulted
        let defs: Vec<SpecializedAgentDef> = Vec::new();
        let backends = RecordingBackends::default();
        let host = std::sync::Arc::new(AHostWithStubAgentTools::new());

        // When
        let backend = create_workflow_backend(
            BackendPorts {
                git: git_program(),
                fs: &tddy_fs_testing::disk_fs(),
                tool_host: host,
            },
            "claude",
            BinaryPathFlags::default(),
            std::path::Path::new("/nonexistent/tools"),
            &defs,
            None,
            &backends,
        )
        .expect("'claude' names a coding backend");

        // Then
        assert_eq!(backend.name(), "claude");
    }
}

#[cfg(test)]
mod agent_def_handover_tests {
    //! `--agent-def-path`: the def a spawning `tddy-daemon` resolved for us, because the name came
    //! from its model registry — a def source this process cannot read. Without the hand-over, the
    //! session would come up as a different agent.
    //!
    //! PRD: docs/ft/web/1-WIP/PRD-2026-08-16-models-and-assistants.md (AC9).

    use super::{resolve_specialized_agent_defs, Args};

    /// The def source the tests resolve against: the api's canonical directory reader over the
    /// test's own fs — the same read production is wired with.
    fn the_agent_defs() -> std::sync::Arc<dyn tddy_discovery_api::api::agent_def::AgentDefSource> {
        std::sync::Arc::new(tddy_discovery_api::api::agent_def::DirectoryAgentDefs)
    }
    use tddy_discovery_api::api::agent_def::{SpecializedAgentDef, SubagentTool};

    /// The def a registry assistant projects onto, carrying its provider's credential.
    fn a_repo_explorer_def() -> SpecializedAgentDef {
        SpecializedAgentDef {
            name: "repo-explorer".to_string(),
            label: Some("Repo explorer".to_string()),
            model: "qwen3:32b".to_string(),
            base_url: "http://127.0.0.1:11434".to_string(),
            api_key: Some("fw-live-secret".to_string()),
            system_prompt: Some("You explore repositories.".to_string()),
            system_prompt_path: None,
            tools: vec![SubagentTool::Read, SubagentTool::Grep],
            max_turns: 10,
            replaces: Vec::new(),
            usage_notes: None,
        }
    }

    /// A def hand-over file holding `json`, as the daemon writes one.
    fn a_handed_over_def_file(dir: &std::path::Path, json: &str) -> std::path::PathBuf {
        let path = dir.join("agent-def.json");
        tddy_fs_testing::Fs::write(&tddy_fs_testing::DiskFs, &path, json.as_bytes())
            .expect("write the handed-over def");
        path
    }

    /// Args naming an empty `<tddyhome>` (so only the carried def resolves) plus
    /// `--agent-def-path`.
    fn args_carrying(
        agent_def_path: Option<std::path::PathBuf>,
        tddy_data_dir: &std::path::Path,
    ) -> Args {
        Args {
            agent: Some("repo-explorer".to_string()),
            agent_def_path,
            tddy_data_dir: Some(tddy_data_dir.to_path_buf()),
            ..an_empty_args()
        }
    }

    fn an_empty_args() -> Args {
        // `Args` has no `Default`; clap's own default parse is the one place that produces a
        // complete value without naming every field.
        use clap::Parser;
        Args::from(super::CoderArgs::parse_from(["tddy-coder"]))
    }

    #[test]
    fn a_carried_def_joins_the_resolvable_set() {
        // Given
        let tddy_home = tempfile::tempdir().unwrap();
        let def = a_repo_explorer_def();
        let path = a_handed_over_def_file(
            tddy_home.path(),
            &serde_json::to_string(&def).expect("serialize the def"),
        );
        let args = args_carrying(Some(path), tddy_home.path());

        // When
        let defs = resolve_specialized_agent_defs(
            &tddy_fs_testing::DiskFs,
            &args,
            the_agent_defs().as_ref(),
        )
        .expect("the carried def must resolve");

        // Then
        assert_eq!(
            defs.iter().map(|d| d.name.as_str()).collect::<Vec<_>>(),
            vec!["repo-explorer"]
        );
        assert_eq!(defs[0], def);
    }

    #[test]
    fn a_carried_def_keeps_the_provider_credential_it_was_written_with() {
        // Given — the field that decides whether every model call 401s
        let tddy_home = tempfile::tempdir().unwrap();
        let path = a_handed_over_def_file(
            tddy_home.path(),
            &serde_json::to_string(&a_repo_explorer_def()).expect("serialize the def"),
        );
        let args = args_carrying(Some(path), tddy_home.path());

        // When
        let defs = resolve_specialized_agent_defs(
            &tddy_fs_testing::DiskFs,
            &args,
            the_agent_defs().as_ref(),
        )
        .expect("the carried def must resolve");

        // Then
        assert_eq!(defs[0].api_key.as_deref(), Some("fw-live-secret"));
    }

    #[test]
    fn a_malformed_carried_def_fails_the_run() {
        // Given
        let tddy_home = tempfile::tempdir().unwrap();
        let path = a_handed_over_def_file(tddy_home.path(), "{\"name\":\"repo-explorer\"}");
        let args = args_carrying(Some(path), tddy_home.path());

        // When
        let error = resolve_specialized_agent_defs(
            &tddy_fs_testing::DiskFs,
            &args,
            the_agent_defs().as_ref(),
        )
        .expect_err("a def that cannot be read must not be dropped");

        // Then
        assert!(
            error
                .to_string()
                .contains("--agent-def-path does not hold a valid agent def"),
            "the failure must name the flag that could not be read; got: {error}"
        );
    }

    #[test]
    fn a_carried_def_that_is_not_there_fails_the_run() {
        // Given — the daemon named a file this process cannot read
        let tddy_home = tempfile::tempdir().unwrap();
        let args = args_carrying(
            Some(tddy_home.path().join("agent-def.json")),
            tddy_home.path(),
        );

        // When
        let error = resolve_specialized_agent_defs(
            &tddy_fs_testing::DiskFs,
            &args,
            the_agent_defs().as_ref(),
        )
        .expect_err("a def that cannot be read must not be dropped");

        // Then
        assert!(
            error
                .to_string()
                .contains("--agent-def-path could not be read"),
            "the failure must name the flag that could not be read; got: {error}"
        );
    }

    #[test]
    fn the_credential_a_def_carries_is_kept_out_of_its_debug_form() {
        // Given — a def is logged whole in several places
        let def = a_repo_explorer_def();

        // When
        let printed = format!("{def:?}");

        // Then
        assert!(
            !printed.contains("fw-live-secret"),
            "the credential leaked into a log-shaped rendering: {printed}"
        );
        assert!(
            printed.contains("api_key: Some(\"<redacted>\")"),
            "the reader must still see that there *is* a credential: {printed}"
        );
    }
}

/// Resolve conversation_output and debug_output defaults to session_dir/logs/ when not set.
/// Returns the resolved conversation output path for use in context.
fn resolve_log_defaults(
    fs: &std::sync::Arc<dyn tddy_fs_contract::Fs>,
    args: &Args,
    session_dir: &Path,
) -> Option<PathBuf> {
    tddy_core::resolve_log_defaults(
        fs.clone(),
        args.conversation_output.clone(),
        None::<&Path>,
        session_dir,
    )
}

/// Build context_values for a goal from args and session_dir.
fn build_goal_context(
    fs: &dyn tddy_fs_contract::Fs,
    args: &Args,
    session_dir: Option<&PathBuf>,
    conversation_output: &Option<PathBuf>,
    resolved_agent_for_model: &str,
    extra: impl FnOnce(&mut std::collections::HashMap<String, serde_json::Value>),
) -> std::collections::HashMap<String, serde_json::Value> {
    let inherit_stdin = io::stdin().is_terminal();
    let mut ctx = std::collections::HashMap::new();
    let model_val = args.model.clone().unwrap_or_else(|| {
        crate::agent_registry_cli::default_model_for_agent(resolved_agent_for_model).to_string()
    });
    ctx.insert(
        "model".to_string(),
        serde_json::to_value(model_val).unwrap(),
    );
    ctx.insert("agent_output".to_string(), serde_json::json!(true));
    ctx.insert(
        "conversation_output_path".to_string(),
        serde_json::to_value(conversation_output.clone()).unwrap(),
    );
    ctx.insert(
        "inherit_stdin".to_string(),
        serde_json::json!(inherit_stdin),
    );
    ctx.insert(
        "allowed_tools".to_string(),
        serde_json::to_value(args.allowed_tools.clone()).unwrap(),
    );
    ctx.insert("debug".to_string(), serde_json::json!(is_debug_mode(args)));
    if let Some(ref sid) = args.session_id {
        ctx.insert("session_id".to_string(), serde_json::json!(sid.clone()));
    }
    if let Some(p) = session_dir {
        ctx.insert("session_dir".to_string(), serde_json::to_value(p).unwrap());
        let codex_tid_path = p.join(tddy_core::CODEX_THREAD_ID_FILENAME);
        if let Ok(s) = tddy_fs_contract::Fs::read_to_string(fs, &codex_tid_path) {
            let trimmed = s.trim().to_string();
            if !trimmed.is_empty() {
                ctx.insert("codex_thread_id".to_string(), serde_json::json!(trimmed));
            }
        }
        // Repo root is stored in changeset.repo_path (set when plan started). Use it for worktree creation.
        let output_dir = tddy_core::read_changeset_on(fs, p)
            .ok()
            .and_then(|cs| cs.repo_path.map(PathBuf::from))
            .or_else(|| std::env::current_dir().ok())
            .unwrap_or_else(|| PathBuf::from("."));
        ctx.insert(
            "output_dir".to_string(),
            serde_json::to_value(output_dir).unwrap(),
        );
    }
    extra(&mut ctx);
    ctx
}

/// The host's git program and filesystem, as the plain-mode goal runners take them.
#[derive(Clone, Copy)]
struct RunPorts<'a> {
    git: &'a RunGit,
    fs: &'a std::sync::Arc<dyn tddy_fs_contract::Fs>,
}

/// Run a single goal via WorkflowEngine with clarification loop. Prints output on success unless print_output is false.
/// When shutdown is set during plan approval (e.g. by SIGINT handler), prints "Session: (workflow did not complete)" and returns Ok.
fn run_goal_plain(
    ports: RunPorts<'_>,
    args: &Args,
    backend: SharedBackend,
    goal: &str,
    context_values: std::collections::HashMap<String, serde_json::Value>,
    print_output: bool,
    shutdown: &AtomicBool,
) -> anyhow::Result<()> {
    let RunPorts { git, fs } = ports;
    let storage_dir = context_values
        .get("session_dir")
        .and_then(|v| serde_json::from_value::<PathBuf>(v.clone()).ok())
        .map(|p| tddy_core::workflow::session::workflow_engine_storage_dir(&p))
        .unwrap_or_else(|| std::env::temp_dir().join("tddy-flowrunner-session"));
    tddy_fs_contract::Fs::create_dir_all(&**fs, &storage_dir)
        .context("create session storage dir")?;
    let recipe = recipe_arc_for_args(git, fs, args)?;
    let hooks = recipe.create_hooks(None);
    let engine = WorkflowEngine::with_fs(
        recipe.clone(),
        backend.clone(),
        storage_dir,
        Some(hooks),
        fs.clone(),
    );

    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .context("create tokio runtime")?;

    let goal_id = GoalId::new(goal);
    let mut result = rt
        .block_on(engine.run_goal(&goal_id, context_values.clone()))
        .map_err(|e| anyhow::anyhow!("WorkflowEngine: {}", e))?;

    loop {
        match &result.status {
            ExecutionStatus::Completed | ExecutionStatus::Paused { .. } => {
                let session_opt = rt
                    .block_on(engine.get_session(&result.session_id))
                    .map_err(|e| anyhow::anyhow!("get session: {}", e))?;
                let session_dir: PathBuf = session_opt
                    .as_ref()
                    .and_then(|s| {
                        s.context
                            .get_sync("session_dir")
                            .or_else(|| s.context.get_sync("output_dir"))
                    })
                    .unwrap_or_else(|| {
                        args.session_dir
                            .clone()
                            .unwrap_or_else(|| PathBuf::from("."))
                    });
                let output: Option<String> = session_opt
                    .as_ref()
                    .and_then(|s| s.context.get_sync("output"));

                if print_output {
                    print_goal_output(goal, output.as_deref(), &session_dir, recipe.as_ref())?;
                }
                print_session_info_on_exit(&session_dir);
                return Ok(());
            }
            ExecutionStatus::ElicitationNeeded { ref event } => {
                let session_dir: PathBuf = rt
                    .block_on(engine.get_session(&result.session_id))
                    .ok()
                    .flatten()
                    .and_then(|s| {
                        s.context
                            .get_sync("session_dir")
                            .or_else(|| s.context.get_sync("output_dir"))
                    })
                    .unwrap_or_else(|| {
                        args.session_dir
                            .clone()
                            .unwrap_or_else(|| PathBuf::from("."))
                    });
                match event {
                    tddy_core::ElicitationEvent::DocumentApproval { ref content } => {
                        let mut current_prd = content.clone();
                        loop {
                            let answer = match plain::read_plan_approval_plain(&current_prd) {
                                Ok(a) => a,
                                Err(e) => {
                                    if e.downcast_ref::<std::io::Error>()
                                        .is_some_and(|io| io.kind() == io::ErrorKind::Interrupted)
                                        && shutdown.load(Ordering::Relaxed)
                                    {
                                        if let Some(sid) = args.session_id.as_ref() {
                                            let dir = session_artifact_dir_for_args(args)
                                                .unwrap_or_else(|| {
                                                    PathBuf::from("(session dir not created)")
                                                });
                                            print_session_id_on_exit(sid, &dir);
                                        }
                                        return Ok(());
                                    }
                                    return Err(e.context("plan approval"));
                                }
                            };
                            if answer.eq_ignore_ascii_case("approve") {
                                break;
                            }
                            run_plan_refinement(
                                git,
                                fs,
                                args,
                                &backend,
                                &rt,
                                &session_dir,
                                &answer,
                            )?;
                            current_prd = recipe
                                .read_primary_session_document_utf8(&session_dir)
                                .unwrap_or_else(|| current_prd.clone());
                        }
                    }
                    tddy_core::ElicitationEvent::WorktreeConfirmation { .. } => {
                        anyhow::bail!(
                            "WorktreeConfirmation not supported in plain mode; use --daemon"
                        );
                    }
                }
                if print_output {
                    let session_opt = rt
                        .block_on(engine.get_session(&result.session_id))
                        .ok()
                        .flatten();
                    let output: Option<String> = session_opt
                        .as_ref()
                        .and_then(|s| s.context.get_sync("output"));
                    print_goal_output(goal, output.as_deref(), &session_dir, recipe.as_ref())?;
                }
                print_session_info_on_exit(&session_dir);
                return Ok(());
            }
            ExecutionStatus::WaitingForInput { .. } => {
                let session = rt
                    .block_on(engine.get_session(&result.session_id))
                    .map_err(|e| anyhow::anyhow!("get session: {}", e))?
                    .ok_or_else(|| anyhow::anyhow!("session not found"))?;
                if !waiting_for_input_has_pending_questions(&session.context) {
                    let session_dir: PathBuf = session
                        .context
                        .get_sync("session_dir")
                        .or_else(|| session.context.get_sync("output_dir"))
                        .unwrap_or_else(|| {
                            args.session_dir
                                .clone()
                                .unwrap_or_else(|| PathBuf::from("."))
                        });
                    let output: Option<String> = session.context.get_sync("output");
                    if print_output {
                        print_goal_output(goal, output.as_deref(), &session_dir, recipe.as_ref())?;
                    }
                    print_session_info_on_exit(&session_dir);
                    return Ok(());
                }
                let questions: Vec<tddy_core::ClarificationQuestion> = session
                    .context
                    .get_sync("pending_questions")
                    .ok_or_else(|| anyhow::anyhow!("no pending questions"))?;
                let answers = plain::read_answers_plain(&questions).context("read answers")?;
                let mut updates = std::collections::HashMap::new();
                updates.insert("answers".to_string(), serde_json::json!(answers));
                rt.block_on(engine.update_session_context(&result.session_id, updates))
                    .map_err(|e| anyhow::anyhow!("update session: {}", e))?;
                result = rt
                    .block_on(engine.run_session(&result.session_id))
                    .map_err(|e| anyhow::anyhow!("run session: {}", e))?;
            }
            ExecutionStatus::Error(msg) => anyhow::bail!("Workflow error: {}", msg),
        }
    }
}

fn print_goal_output(
    goal: &str,
    output: Option<&str>,
    session_dir: &Path,
    recipe: &dyn WorkflowRecipe,
) -> anyhow::Result<()> {
    recipe
        .plain_goal_cli_output(&GoalId::new(goal), output, session_dir)
        .map_err(|e| anyhow::anyhow!(e))
}

fn run_full_workflow_tui(
    git: &RunGit,
    fs: &std::sync::Arc<dyn tddy_fs_contract::Fs>,
    args: &Args,
    shutdown: Arc<AtomicBool>,
    host: ParticipantHost,
    engines: RunEngines,
    specialized: &SpecializedAgentPorts,
) -> anyhow::Result<()> {
    let RunEngines {
        build_engine,
        tasks_factory,
        plugins,
    } = engines;
    std::env::set_var("TDDY_QUIET", "1");
    log::set_max_level(log::LevelFilter::Debug);

    let tddy_data_dir = resolve_tddy_data_dir(args);

    if let Some(session_dir) = session_artifact_dir_for_args(args) {
        let logs = session_dir.join("logs");
        tddy_core::toolcall::set_toolcall_log_dir(fs.clone(), &logs);
    }

    tddy_session_catalog::register_build_catalog_provider(tddy_bsp::build_catalog_provider(
        build_engine.clone(),
        plugins.clone(),
    ));
    // Populate `<session_dir>/catalog.db` in the background (written for later reads).
    if let Some(catalog_session_dir) = args.session_dir.clone() {
        spawn_session_catalog_populate(
            fs,
            catalog_session_dir,
            std::env::current_dir().ok(),
            resolve_tddy_data_dir(args),
            args.session_id.clone().unwrap_or_default(),
            std::sync::Arc::clone(&tasks_factory),
        );
    }
    let (socket_path, tool_call_rx) = match tddy_core::toolcall::start_toolcall_listener(
        fs.clone(),
        args.session_dir.clone(),
        std::env::current_dir().ok(),
        tddy_data_dir.clone(),
    ) {
        Ok((path, rx)) => (Some(path), Some(rx)),
        Err(_) => (None, None),
    };
    // At fn scope so the async serve block below can capture it for the session participant's tool
    // executor (relays non-engine Inspector tool invocations over this socket).
    let socket_path_for_exec = socket_path.clone();
    let (event_tx, _) = tokio::sync::broadcast::channel(256);
    let (intent_tx, intent_rx) = std::sync::mpsc::channel();
    let mut presenter = match args.agent.as_deref() {
        Some(a) => {
            let m = args
                .model
                .as_deref()
                .unwrap_or_else(|| crate::agent_registry_cli::default_model_for_agent(a));
            Presenter::new(
                a,
                m,
                recipe_arc_for_args(git, fs, args)?,
                tddy_data_dir.clone(),
                workflow_host(fs.clone()),
            )
        }
        None => {
            let m = args
                .model
                .as_deref()
                .unwrap_or_else(|| crate::agent_registry_cli::default_model_for_agent("claude"));
            Presenter::new(
                "claude",
                m,
                recipe_arc_for_args(git, fs, args)?,
                tddy_data_dir.clone(),
                workflow_host(fs.clone()),
            )
        }
    }
    .with_broadcast(event_tx.clone())
    .with_intent_sender(intent_tx.clone())
    .with_recipe_resolver({
        let recipe_git = git.clone();
        let fs = fs.clone();
        Arc::new(move |name: &str| crate::recipe::disk_recipe(&recipe_git, &fs, name))
    });
    // Persist + broadcast the agent's own tool calls for this session (served live by the coder
    // participant's `StreamSessionActivity`).
    if let Some(dir) = args.session_dir.clone() {
        let source = agent_activity_source_for(args.agent.as_deref().unwrap_or("claude"));
        // This run's checkout is the directory it was started in — the same one the session's
        // `SessionConnectionService` and tool executor below take as their worktree. `None` when the
        // cwd cannot be read at all, so a record says it does not know its base rather than naming
        // a directory nobody resolved.
        presenter.set_agent_activity_context(
            dir,
            std::env::current_dir().ok(),
            source,
            std::sync::Arc::new(tddy_core::git_head::FsHeadReader::new(fs.clone())),
        );
    }
    let presenter = Arc::new(Mutex::new(presenter));

    if args.agent.is_none() {
        let q = crate::agent_registry_cli::builtin_backend_selection_question();
        let idx = crate::agent_registry_cli::preselected_index_for_agent(
            crate::agent_registry_cli::backend_agent_ids(
                tddy_coding_agent_specs::CodingAgentRegistry::builtin_cached(),
            )
            .first()
            .map(String::as_str)
            .unwrap_or(""),
        );
        let cursor_path_for_factory = args.cursor_agent_path.clone();
        let codex_path_for_factory = args.codex_cli_path.clone();
        let codex_acp_path_for_factory = args.codex_acp_cli_path.clone();
        let opencode_path_for_factory = args.opencode_cli_path.clone();
        let tools_dir_for_factory = resolve_tddy_data_dir(args).join("tools");
        let specialized_agent_defs_for_factory =
            resolve_specialized_agent_defs(&**fs, args, &*specialized.agent_defs)?;
        let provider_route_for_factory =
            load_provider_route(&**fs, args.provider_route_path.as_deref())?;
        let specialized_backends_for_factory = Arc::clone(&specialized.backends);
        let mut p = presenter.lock().unwrap();
        p.set_backend_default_models(crate::agent_registry_cli::backend_default_models(
            tddy_coding_agent_specs::CodingAgentRegistry::builtin_cached(),
        ));
        let git_for_factory = git.program.clone();
        let fs_for_factory = fs.clone();
        p.configure_deferred_workflow_start(
            Box::new(move |agent: &str| {
                verify_tddy_tools_available(agent).map_err(|e| e.to_string())?;
                create_workflow_backend(
                    BackendPorts {
                        git: git_for_factory.clone(),
                        fs: &fs_for_factory,
                        tool_host: Arc::new(tddy_actions::tool::ProcessToolHost::new(
                            fs_for_factory.clone(),
                        )),
                    },
                    agent,
                    BinaryPathFlags {
                        cursor_agent: cursor_path_for_factory.as_deref(),
                        codex_cli: codex_path_for_factory.as_deref(),
                        codex_acp_cli: codex_acp_path_for_factory.as_deref(),
                        opencode_cli: opencode_path_for_factory.as_deref(),
                    },
                    &tools_dir_for_factory,
                    &specialized_agent_defs_for_factory,
                    provider_route_for_factory.clone(),
                    &*specialized_backends_for_factory,
                )
                .map_err(|e| e.to_string())
            }),
            PendingWorkflowStart {
                output_dir: cli_output_dir_param(args),
                session_dir: args.session_dir.clone(),
                initial_prompt: args.prompt.clone(),
                conversation_output_path: args.conversation_output.clone(),
                debug_output_path: None,
                debug: is_debug_mode(args),
                session_id: args.session_id.clone(),
                socket_path,
                tool_call_rx,
            },
            args.model.clone(),
        );
        p.show_backend_selection(q, idx);
    } else {
        let agent = args.agent.as_deref().unwrap();
        let backend = create_backend_for_args(git, fs, args, agent, specialized)?;
        presenter.lock().unwrap().start_workflow(
            backend,
            cli_output_dir_param(args),
            args.session_dir.clone(),
            args.prompt.clone(),
            args.conversation_output.clone(),
            None,
            is_debug_mode(args),
            args.session_id.clone(),
            socket_path,
            tool_call_rx,
        );
    }

    let has_token = args.livekit_token.is_some();
    let has_key_secret = args.livekit_api_key.is_some() && args.livekit_api_secret.is_some();
    let livekit_enabled = args.livekit_url.is_some()
        && (has_token || has_key_secret)
        && args.livekit_room.is_some()
        && args.livekit_identity.is_some();

    let presenter_for_factory = presenter.clone();
    let view_factory: Arc<dyn Fn() -> Option<tddy_core::ViewConnection> + Send + Sync> =
        Arc::new(move || {
            presenter_for_factory
                .lock()
                .ok()
                .and_then(|p| p.connect_view())
        });

    if let Some(port) = args.grpc {
        // From the view factory, as on every other transport: a client that connects after a question was asked is told it.
        let service = tddy_service::TddyRemoteService::with_view_factory(view_factory.clone());
        let terminal_svc = tddy_service::TerminalServiceVirtualTui::new(Arc::new(
            tddy_tui::PresenterVirtualTuis::new(fs.clone(), view_factory.clone(), args.mouse),
        ));
        std::thread::spawn(move || {
            let rt = tokio::runtime::Builder::new_multi_thread()
                .enable_all()
                .build()
                .expect("tokio runtime");
            let result: anyhow::Result<()> = rt.block_on(async move {
                let addr: std::net::SocketAddr = ([0, 0, 0, 0], port).into();
                let listener = tokio::net::TcpListener::bind(addr).await?;
                // The bound address, not `port`: `--grpc 0` asks the kernel for a free port, and a
                // caller learns which one from this line.
                log::info!("gRPC server listening on {}", listener.local_addr()?);
                tonic::transport::Server::builder()
                    .add_service(
                        tddy_service::gen::tddy_remote_server::TddyRemoteServer::new(service),
                    )
                    .add_service(
                        tddy_service::tonic_terminal::terminal_service_server::TerminalServiceServer::new(terminal_svc),
                    )
                    .serve_with_incoming(tokio_stream::wrappers::TcpListenerStream::new(listener))
                    .await
                    .map_err(anyhow::Error::from)
            });
            result.expect("gRPC server failed")
        });
    }

    if livekit_enabled {
        let (terminal_service, _metadata_tx, metadata_rx) =
            terminal_and_codex_oauth_for_livekit(fs, view_factory.clone(), args.mouse);
        let codex_oauth_watch = args
            .session_dir
            .clone()
            .map(|d| d.join(tddy_core::CODEX_OAUTH_AUTHORIZE_URL_FILENAME));
        let shutdown = shutdown.clone();
        // Session-scoped ConnectionService on the coder's own participant (see the interactive
        // site above for the full rationale). The tool executor dispatches against the coder's
        // current working directory (the repo under development), mirroring the interactive path's
        // `agent_working_dir`. FIXME: wire the `session` metadata tap into this headless path's own
        // thread/runtime (the interactive path above now spawns `spawn_session_metadata_tap`).
        // The coder's presenter events, for this session's own ACP transcript
        // (`acp-transcript.jsonl`), served read-only by `StreamAcpReplay`.
        let transcript_fs = fs.clone();
        let transcript_events = event_tx.subscribe();
        let transcript_dir = args
            .session_dir
            .clone()
            .unwrap_or_else(|| std::path::PathBuf::from("."));
        let session_connection_svc = crate::session_participant::SessionConnectionService {
            fs: fs.clone(),
            session_id: args.session_id.clone().unwrap_or_default(),
            session_token: args.livekit_token.clone().unwrap_or_default(),
            tool_calls_path: args
                .session_dir
                .clone()
                .unwrap_or_else(|| std::path::PathBuf::from("."))
                .join("tool-calls.jsonl"),
            tools: crate::session_participant::coder_session_tool_catalog_full(),
            executor: std::sync::Arc::new(crate::session_participant::CoderSessionToolExecutor {
                fs: fs.clone(),
                worktree_root: std::env::current_dir()
                    .unwrap_or_else(|_| std::path::PathBuf::from(".")),
                tasks: tasks_factory.new_tasks(),
                session_id: args.session_id.clone().unwrap_or_default(),
                toolcall_socket_path: socket_path_for_exec.clone(),
                session_dir: args
                    .session_dir
                    .clone()
                    .unwrap_or_else(|| std::path::PathBuf::from(".")),
            }),
            worktree: std::env::current_dir().unwrap_or_else(|_| std::path::PathBuf::from(".")),
            terminal_manager: std::sync::Arc::new(
                crate::session_participant::terminal_manager::TerminalManager::new(
                    tasks_factory.new_tasks(),
                ),
            ),
            agent_activity_dir: args
                .session_dir
                .clone()
                .unwrap_or_else(|| std::path::PathBuf::from(".")),
            presenter_events: Some(event_tx.clone()),
        };
        // The session's three coordinates — `the pre-unbundle monolithic RPC coordinate`,
        // `terminal_session.TerminalSessionService` and `activity.ActivityService` — over one
        // service object, so a terminal started on either is the same terminal, and the activity
        // this session reports is the activity it replays.
        let session_entries =
            crate::session_participant::session_service_entries(session_connection_svc);
        let livekit_entries = if has_key_secret {
            let token_provider = token_provider_from_args(args, host.as_ref())?;
            // Unauthenticated on purpose. This registration is served *inside*
            // `args.livekit_room` over the coder's own LiveKit participant, so every caller has
            // already been admitted to that room by a token the daemon minted. As above, the coder
            // has no signer with which to verify a `session_token`. The `daemon-*` identity
            // refusal is enforced inside the service and applies here too.
            let token_service_impl =
                tddy_service::TokenServiceImpl::unauthenticated(token_provider);
            let terminal_server = tddy_service::TerminalServiceServer::new(terminal_service);
            let token_server = tddy_service::TokenServiceServer::new(token_service_impl);
            let tunnel_server = tddy_service::LoopbackTunnelServiceServer::new(
                tddy_service::LoopbackTunnelServiceImpl,
            );
            let mut multi_entries = vec![
                tddy_rpc::ServiceEntry {
                    name: "terminal.TerminalService",
                    service: std::sync::Arc::new(terminal_server)
                        as std::sync::Arc<dyn tddy_rpc::RpcService>,
                },
                tddy_rpc::ServiceEntry {
                    name: "token.TokenService",
                    service: std::sync::Arc::new(token_server)
                        as std::sync::Arc<dyn tddy_rpc::RpcService>,
                },
                tddy_rpc::ServiceEntry {
                    name: tddy_service::LoopbackTunnelServiceServer::<
                        tddy_service::LoopbackTunnelServiceImpl,
                    >::NAME,
                    service: std::sync::Arc::new(tunnel_server)
                        as std::sync::Arc<dyn tddy_rpc::RpcService>,
                },
            ];
            multi_entries.extend(session_entries);
            multi_entries
        } else {
            let mut livekit_entries2 = vec![
                tddy_rpc::ServiceEntry {
                    name: "terminal.TerminalService",
                    service: std::sync::Arc::new(tddy_service::TerminalServiceServer::new(
                        terminal_service,
                    )) as std::sync::Arc<dyn tddy_rpc::RpcService>,
                },
                tddy_rpc::ServiceEntry {
                    name: tddy_service::LoopbackTunnelServiceServer::<
                        tddy_service::LoopbackTunnelServiceImpl,
                    >::NAME,
                    service: std::sync::Arc::new(tddy_service::LoopbackTunnelServiceServer::new(
                        tddy_service::LoopbackTunnelServiceImpl,
                    )) as std::sync::Arc<dyn tddy_rpc::RpcService>,
                },
            ];
            livekit_entries2.extend(session_entries);
            livekit_entries2
        };
        // Mount the Presenter View-adapter (TddyRemote) onto the LiveKit surface too, not just
        // the local gRPC port — a browser View reaches the Presenter over LiveKit, and via
        // connect_view each opened stream replays the current state snapshot.
        let livekit_multi =
            tddy_service::session_view_adapter_surface(livekit_entries, view_factory.clone());
        let (join, reconnect) = participant_join_from_args(args);
        let host = host.clone();
        std::thread::spawn(move || {
            let rt = tokio::runtime::Builder::new_multi_thread()
                .enable_all()
                .build()
                .expect("tokio runtime");
            rt.block_on(async move {
                let transcript = crate::session_participant::spawn_acp_transcript_writer(
                    transcript_fs,
                    transcript_events,
                    transcript_dir,
                );
                let options = ParticipantOptions {
                    metadata: Some(metadata_rx),
                    codex_oauth_watch,
                    projects_registry_dir: None,
                    reconnect,
                    shutdown,
                };
                serve_until_ended(host, join, livekit_multi, options).await;
                // The session goes on without its room, and so does its transcript.
                if let Err(error) = transcript.await {
                    log::warn!("the ACP transcript writer failed: {error}");
                }
            });
        });
    }

    if let (Some(web_port), Some(ref web_bundle_path)) = (args.web_port, &args.web_bundle_path) {
        let path = web_bundle_path.clone();
        let web_host = args.web_host.as_deref().unwrap_or("0.0.0.0").to_string();
        let rpc_router = if has_key_secret {
            let token_provider = token_provider_from_args(args, host.as_ref())?;
            // Unauthenticated on purpose, for the same reason as the coder's other `--web-port`
            // registration above: no session-token signer, so an authenticator here would refuse
            // every caller. The `daemon-*` identity refusal is enforced inside the service.
            let token_service_impl =
                tddy_service::TokenServiceImpl::unauthenticated(token_provider);
            let token_server = tddy_service::TokenServiceServer::new(token_service_impl);
            let echo_server = tddy_service::EchoServiceServer::new(tddy_service::EchoServiceImpl);
            let mut entries = vec![
                tddy_rpc::ServiceEntry {
                    name: "test.EchoService",
                    service: std::sync::Arc::new(echo_server)
                        as std::sync::Arc<dyn tddy_rpc::RpcService>,
                },
                tddy_rpc::ServiceEntry {
                    name: "token.TokenService",
                    service: std::sync::Arc::new(token_server)
                        as std::sync::Arc<dyn tddy_rpc::RpcService>,
                },
            ];
            if let Some(auth_entry) = build_auth_service_entry(args) {
                entries.push(auth_entry);
            }
            let names: Vec<&str> = entries.iter().map(|e| e.name).collect();
            entries.push(tddy_service::reflection_entry_from(&names));
            let multi = tddy_rpc::MultiRpcService::new(entries);
            Some(tddy_connectrpc::connect_router(tddy_rpc::RpcBridge::new(
                multi,
            )))
        } else {
            let echo_server = tddy_service::EchoServiceServer::new(tddy_service::EchoServiceImpl);
            let mut entries = vec![tddy_rpc::ServiceEntry {
                name: "test.EchoService",
                service: std::sync::Arc::new(echo_server)
                    as std::sync::Arc<dyn tddy_rpc::RpcService>,
            }];
            if let Some(auth_entry) = build_auth_service_entry(args) {
                entries.push(auth_entry);
            }
            let names: Vec<&str> = entries.iter().map(|e| e.name).collect();
            entries.push(tddy_service::reflection_entry_from(&names));
            let multi = tddy_rpc::MultiRpcService::new(entries);
            Some(tddy_connectrpc::connect_router(tddy_rpc::RpcBridge::new(
                multi,
            )))
        };
        let client_config = build_client_config(args);
        std::thread::spawn(move || {
            let rt = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .expect("tokio runtime for web server");
            if let Err(e) = rt.block_on(crate::web_server::serve_web_bundle(
                &web_host,
                web_port,
                path,
                rpc_router,
                Some(client_config),
            )) {
                log::error!("Web server error: {}", e);
            }
        });
    }

    let conn = presenter
        .lock()
        .unwrap()
        .connect_view()
        .expect("connect_view requires broadcast and intent_tx");
    let shutdown_for_thread = shutdown.clone();
    let presenter_for_thread = presenter.clone();
    let presenter_handle = std::thread::spawn(move || loop {
        if shutdown_for_thread.load(Ordering::Relaxed) {
            break;
        }
        while let Ok(intent) = intent_rx.try_recv() {
            if let Ok(mut p) = presenter_for_thread.lock() {
                p.handle_intent(intent);
            }
        }
        if let Ok(mut p) = presenter_for_thread.lock() {
            p.poll_tool_calls();
            p.poll_workflow();
            if p.state().should_quit {
                break;
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    });

    if args.stdio {
        // `--stdio` dedicates this process's real stdin/stdout to RPC framing (see
        // `tddy_core::stdio_safety`) — serve the same remote-control surface as `--grpc`, but
        // never touch physical fd 1 for TUI rendering (no `run_event_loop`/crossterm here).
        // Uses `with_view_factory` (not a raw `PresenterHandle`) so a client that connects after
        // agent output was already produced still gets a snapshot replay — same architecture as
        // the gRPC/LiveKit paths above (`connect_view`, the Presenter is the single source of truth).
        let service = tddy_service::proto::remote::TddyRemoteServer::new(
            tddy_service::TddyRemoteService::with_view_factory(view_factory.clone()),
        );
        let rt = tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .expect("tokio runtime");
        let framing = tddy_core::toolcall::stdio_framing()?;
        rt.block_on(async move {
            let connection = framing.open(
                Box::new(tokio::io::stdin()),
                Box::new(tokio::io::stdout()),
                Arc::new(service),
                tddy_rpc::RequestTransport::Pipe,
            );
            connection.run.await;
        });
        shutdown.store(true, Ordering::Relaxed);
    } else {
        tddy_tui::run_event_loop(
            fs.clone(),
            conn,
            shutdown.as_ref(),
            None,
            is_debug_mode(args),
            args.mouse,
        )?;
    }

    presenter_handle.join().expect("presenter thread panicked");

    // If user chose "Continue with agent", exec into claude --resume <session_id>.
    if let Some(tddy_core::ExitAction::ContinueWithAgent { ref session_id }) =
        presenter.lock().unwrap().state().exit_action
    {
        #[cfg(unix)]
        {
            use std::os::unix::process::CommandExt;
            let err = std::process::Command::new("claude")
                .arg("--resume")
                .arg(session_id)
                .exec();
            eprintln!("Failed to exec claude: {}", err);
            std::process::exit(1);
        }
        #[cfg(not(unix))]
        {
            eprintln!("Continue with agent is only supported on Unix platforms");
            std::process::exit(1);
        }
    }

    let workflow_result = presenter.lock().unwrap().take_workflow_result();
    write_post_tui_workflow_exit(
        workflow_result,
        args,
        &mut io::stdout().lock(),
        &mut io::stderr().lock(),
    )?;

    Ok(())
}

/// Distinguishes a genuine clarification pause (backend/recipe explicitly asked a question) from
/// `tddy-workflow-engine`'s `FlowRunner` synthesizing `ExecutionStatus::WaitingForInput` because a task
/// returned `Continue`/`ContinueAndExecute` with no outgoing graph edge (e.g. `FreePromptingRecipe`'s
/// single `prompting` task, by design, so interactive sessions can keep chatting). Only the former
/// carries a non-empty `pending_questions` context value.
fn waiting_for_input_has_pending_questions(
    context: &tddy_core::workflow::context::Context,
) -> bool {
    context
        .get_sync::<Vec<tddy_core::ClarificationQuestion>>("pending_questions")
        .is_some_and(|qs| !qs.is_empty())
}

fn run_full_workflow_plain(
    git: &RunGit,
    fs: &std::sync::Arc<dyn tddy_fs_contract::Fs>,
    args: &Args,
    shutdown: Arc<AtomicBool>,
    specialized: &SpecializedAgentPorts,
) -> anyhow::Result<()> {
    let ports = RunPorts { git, fs };
    let agent_str = resolve_agent_for_full_workflow_plain(args)?;
    let backend = create_backend_for_args(git, fs, args, &agent_str, specialized)?;

    let recipe = recipe_arc_for_args(git, fs, args)?;
    let mut session_dir = args.session_dir.clone().context("session directory")?;
    if recipe.uses_primary_session_document()
        && recipe
            .read_primary_session_document_utf8(&session_dir)
            .is_none()
    {
        tddy_fs_contract::Fs::create_dir_all(&**fs, &session_dir).context("create session dir")?;
        run_plan_bootstrap_in_session_dir(
            git,
            fs,
            args,
            session_dir.as_path(),
            backend.clone(),
            &agent_str,
            &shutdown,
        )?;
    }

    // When the session is at the recipe's initial state (legacy TDD `Init` included) and no primary
    // session document (or no start-goal session), run start goal to complete it.
    let cs_pre = read_changeset_on(&**fs, &session_dir).ok();
    let start_goal_id = recipe.start_goal();
    let start_tag_str = start_goal_id.as_str();
    let plan_needs_completion = cs_pre.as_ref().is_some_and(|c| {
        let st = c.state.current.as_str();
        let at_initial =
            st == recipe.initial_state().as_str() || (recipe.name() == "tdd" && st == "Init");
        recipe.uses_primary_session_document()
            && at_initial
            && (recipe
                .read_primary_session_document_utf8(&session_dir)
                .is_none()
                || get_session_for_tag(c, start_tag_str).is_none())
    });
    if plan_needs_completion {
        let input = cs_pre
            .as_ref()
            .and_then(|c| c.initial_prompt.as_deref())
            .unwrap_or("feature")
            .trim()
            .to_string();
        if !input.is_empty() {
            session_dir = run_plan_to_complete(
                ports,
                args,
                backend.clone(),
                &input,
                &session_dir,
                &agent_str,
                &shutdown,
            )?;
        }
    }

    let run_optional_step_x = session_dir.join("demo-plan.md").exists()
        && plain::read_demo_choice_plain().context("read demo choice")?;

    let cs = read_changeset_on(&**fs, &session_dir).ok();
    let start_goal = match cs.as_ref() {
        Some(c) => tddy_core::start_goal_for_session_continue(recipe.as_ref(), c),
        None => recipe.start_goal(),
    };
    let start_is_full = start_goal == recipe.start_goal();

    let storage_dir = tddy_core::workflow::session::workflow_engine_storage_dir(&session_dir);
    tddy_fs_contract::Fs::create_dir_all(&**fs, &storage_dir)
        .context("create session storage dir")?;
    let hooks = recipe.create_hooks(None);
    let backend_for_refine = backend.clone();
    let engine = WorkflowEngine::with_fs(
        recipe.clone(),
        backend,
        storage_dir,
        Some(hooks),
        fs.clone(),
    );

    let feature_input = cs_pre
        .as_ref()
        .and_then(|c| c.initial_prompt.as_deref())
        .or(args.prompt.as_deref())
        .unwrap_or("feature")
        .trim()
        .to_string();
    let conv = resolve_log_defaults(fs, args, &session_dir);
    // output_dir comes from build_goal_context (repo_path in changeset); do not overwrite with session_dir.parent()
    // — session_dir under ~/.tddy/sessions/ would make parent wrong for worktree creation.
    let context_values =
        build_goal_context(&**fs, args, Some(&session_dir), &conv, &agent_str, |c| {
            c.insert(
                "feature_input".to_string(),
                serde_json::json!(feature_input),
            );
            c.insert(
                "run_optional_step_x".to_string(),
                serde_json::json!(run_optional_step_x),
            );
        });

    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .context("create tokio runtime")?;

    let mut result = if start_is_full {
        rt.block_on(engine.run_full_workflow(context_values))
    } else {
        rt.block_on(engine.run_workflow_from(&start_goal, context_values))
    }
    .map_err(|e| anyhow::anyhow!("WorkflowEngine: {}", e))?;

    loop {
        match &result.status {
            ExecutionStatus::Completed | ExecutionStatus::Paused { .. } => {
                let session_opt = rt
                    .block_on(engine.get_session(&result.session_id))
                    .map_err(|e| anyhow::anyhow!("get session: {}", e))?;
                let output: Option<String> = session_opt
                    .as_ref()
                    .and_then(|s| s.context.get_sync("output"));
                let session_dir_final: PathBuf = session_opt
                    .as_ref()
                    .and_then(|s| {
                        s.context
                            .get_sync("session_dir")
                            .or_else(|| s.context.get_sync("output_dir"))
                    })
                    .unwrap_or(session_dir.clone());
                if let Some(ref out) = output {
                    if let Ok(refactor_out) = parse_refactor_response(out) {
                        if let Ok(eval_content) = tddy_fs_contract::Fs::read_to_string(
                            &**fs,
                            &session_dir_final.join("evaluation-report.md"),
                        ) {
                            if let Ok(eval_out) = parse_evaluate_response(&eval_content) {
                                println!("Evaluation: {}", eval_out.summary);
                            }
                        }
                        println!("{}", refactor_out.summary);
                        println!("Tasks completed: {}", refactor_out.tasks_completed);
                        println!("Tests passing: {}", refactor_out.tests_passing);
                    }
                }
                println!("\nSession dir: {}", session_dir_final.display());
                print_session_info_on_exit(&session_dir_final);
                return Ok(());
            }
            ExecutionStatus::WaitingForInput { .. } => {
                let session = rt
                    .block_on(engine.get_session(&result.session_id))
                    .map_err(|e| anyhow::anyhow!("get session: {}", e))?
                    .ok_or_else(|| anyhow::anyhow!("session not found"))?;
                if !waiting_for_input_has_pending_questions(&session.context) {
                    let output: Option<String> = session.context.get_sync("output");
                    let session_dir_final: PathBuf = session
                        .context
                        .get_sync("session_dir")
                        .or_else(|| session.context.get_sync("output_dir"))
                        .unwrap_or_else(|| session_dir.clone());
                    let goal = result.current_task_id.clone().unwrap_or_default();
                    print_goal_output(
                        &goal,
                        output.as_deref(),
                        &session_dir_final,
                        recipe.as_ref(),
                    )?;
                    println!("\nSession dir: {}", session_dir_final.display());
                    print_session_info_on_exit(&session_dir_final);
                    return Ok(());
                }
                let questions: Vec<tddy_core::ClarificationQuestion> = session
                    .context
                    .get_sync("pending_questions")
                    .ok_or_else(|| anyhow::anyhow!("no pending questions"))?;
                let answers = plain::read_answers_plain(&questions).context("read answers")?;
                let mut updates = std::collections::HashMap::new();
                updates.insert("answers".to_string(), serde_json::json!(answers));
                rt.block_on(engine.update_session_context(&result.session_id, updates))
                    .map_err(|e| anyhow::anyhow!("update session: {}", e))?;
                result = rt
                    .block_on(engine.run_session(&result.session_id))
                    .map_err(|e| anyhow::anyhow!("run session: {}", e))?;
            }
            ExecutionStatus::Error(msg) => anyhow::bail!("Workflow error: {}", msg),
            ExecutionStatus::ElicitationNeeded { ref event } => {
                match event {
                    tddy_core::ElicitationEvent::DocumentApproval { ref content } => {
                        let mut current_prd = content.clone();
                        loop {
                            let answer = plain::read_plan_approval_plain(&current_prd)
                                .context("plan approval")?;
                            if answer.eq_ignore_ascii_case("approve") {
                                break;
                            }
                            run_plan_refinement(
                                git,
                                fs,
                                args,
                                &backend_for_refine,
                                &rt,
                                &session_dir,
                                &answer,
                            )?;
                            current_prd = recipe
                                .read_primary_session_document_utf8(&session_dir)
                                .unwrap_or_else(|| current_prd.clone());
                        }
                    }
                    tddy_core::ElicitationEvent::WorktreeConfirmation { .. } => {
                        anyhow::bail!(
                            "WorktreeConfirmation not supported in plain mode; use --daemon"
                        );
                    }
                }
                result = rt
                    .block_on(engine.run_session(&result.session_id))
                    .map_err(|e| anyhow::anyhow!("run session: {}", e))?;
            }
        }
    }
}

/// Writes initial changeset and `.session.yaml`, then runs the recipe start goal in `session_dir`.
///
/// Used when the primary session document (e.g. `fix-plan.md`) is missing so the plan step must
/// run before the full workflow. The directory is the resolved CLI session path (including
/// explicit `--session-dir`), not a newly allocated UUID folder.
fn run_plan_bootstrap_in_session_dir(
    git: &RunGit,
    fs: &std::sync::Arc<dyn tddy_fs_contract::Fs>,
    args: &Args,
    session_dir: &Path,
    backend: SharedBackend,
    resolved_agent_for_model: &str,
    shutdown: &AtomicBool,
) -> anyhow::Result<()> {
    let ports = RunPorts { git, fs };
    let input = read_feature_input(args).context("read feature description")?;
    let input = input.trim().to_string();
    if input.is_empty() {
        anyhow::bail!("empty feature description");
    }
    let output_dir_for_ctx = resolve_agent_repo_root(args).context("resolve agent repo root")?;
    let recipe = recipe_arc_for_args(git, fs, args)?;
    let start_goal_id = recipe.start_goal();
    let start_g = start_goal_id.as_str();
    let init_cs = tddy_core::changeset::Changeset {
        initial_prompt: Some(input.clone()),
        repo_path: Some(output_dir_for_ctx.display().to_string()),
        recipe: Some(
            args.recipe
                .as_deref()
                .unwrap_or_else(|| crate::default_unspecified_workflow_recipe_cli_name())
                .to_string(),
        ),
        orchestrator_session_id: args.work_queue_parent.clone(),
        ..tddy_core::changeset::Changeset::default()
    };
    tddy_core::changeset::write_changeset_on(&**fs, session_dir, &init_cs)
        .map_err(|e| anyhow::anyhow!("write changeset: {}", e))?;
    tddy_core::write_initial_tool_session_metadata_on(
        &**fs,
        session_dir,
        tddy_core::InitialToolSessionMetadataOpts {
            project_id: args.project_id.clone().unwrap_or_default(),
            repo_path: Some(output_dir_for_ctx.display().to_string()),
            pid: Some(std::process::id()),
            tool: std::env::args().next(),
            livekit_room: None,
            previous_session_id: args.work_item_base.clone(),
            session_type: Some(declared_tool_session_type(&**fs, args)?),
            model: None,

            activity_status: None,
            hook_token: None,
            sandbox: None,
            agent: Some(resolved_agent_for_model.to_string()),
            recipe: args.recipe.clone(),
        },
    )
    .map_err(|e| anyhow::anyhow!("write session metadata: {}", e))?;

    let session_dir_buf = session_dir.to_path_buf();
    let conv = resolve_log_defaults(fs, args, &session_dir_buf);
    let ctx = build_goal_context(
        &**fs,
        args,
        Some(&session_dir_buf),
        &conv,
        resolved_agent_for_model,
        |c| {
            c.insert("feature_input".to_string(), serde_json::json!(input));
        },
    );
    run_goal_plain(ports, args, backend, start_g, ctx, false, shutdown)?;
    Ok(())
}

fn run_plan_to_complete(
    ports: RunPorts<'_>,
    args: &Args,
    backend: SharedBackend,
    input: &str,
    session_dir: &PathBuf,
    resolved_agent_for_model: &str,
    shutdown: &AtomicBool,
) -> anyhow::Result<PathBuf> {
    let RunPorts { git, fs } = ports;
    // output_dir from build_goal_context (repo_path in changeset); session_dir.parent() wrong when under ~/.tddy/sessions/
    let conv = resolve_log_defaults(fs, args, session_dir);
    let ctx = build_goal_context(
        &**fs,
        args,
        Some(session_dir),
        &conv,
        resolved_agent_for_model,
        |c| {
            c.insert("feature_input".to_string(), serde_json::json!(input));
        },
    );
    let recipe = recipe_arc_for_args(git, fs, args)?;
    let start_goal_id = recipe.start_goal();
    let start_g = start_goal_id.as_str();
    run_goal_plain(ports, args, backend, start_g, ctx, false, shutdown)?;
    Ok(session_dir.clone())
}

/// Run plan refinement: re-run the plan goal with feedback, handling clarification.
fn run_plan_refinement(
    git: &RunGit,
    fs: &std::sync::Arc<dyn tddy_fs_contract::Fs>,
    args: &Args,
    backend: &SharedBackend,
    rt: &tokio::runtime::Runtime,
    session_dir: &Path,
    feedback: &str,
) -> anyhow::Result<()> {
    let feature_input = read_changeset_on(&**fs, session_dir)
        .ok()
        .and_then(|c| c.initial_prompt.clone())
        .unwrap_or_else(|| "feature".to_string());
    let recipe = recipe_arc_for_args(git, fs, args)?;
    let refine_goal = recipe.plan_refinement_goal();
    let refine_tag = refine_goal.as_str();
    let session_id_for_refine = read_changeset_on(&**fs, session_dir)
        .ok()
        .and_then(|c| get_session_for_tag(&c, refine_tag));
    // output_dir from build_goal_context (repo_path in changeset); session_dir.parent() wrong when under ~/.tddy/sessions/
    let refine_storage = tddy_core::workflow::session::workflow_engine_storage_dir(session_dir);
    tddy_fs_contract::Fs::create_dir_all(&**fs, &refine_storage)
        .context("create refine session dir")?;
    let refine_hooks = recipe.create_hooks(None);
    let refine_engine = WorkflowEngine::with_fs(
        recipe.clone(),
        backend.clone(),
        refine_storage,
        Some(refine_hooks),
        fs.clone(),
    );
    let session_dir_buf = session_dir.to_path_buf();
    let conv = resolve_log_defaults(fs, args, &session_dir_buf);
    let mut refine_ctx = build_goal_context(
        &**fs,
        args,
        Some(&session_dir_buf),
        &conv,
        backend.name(),
        |c| {
            c.insert(
                "feature_input".to_string(),
                serde_json::json!(feature_input),
            );
            c.insert(
                "refinement_feedback".to_string(),
                serde_json::json!(feedback),
            );
        },
    );
    if let Some(sid) = session_id_for_refine {
        refine_ctx.insert("session_id".to_string(), serde_json::json!(sid));
    }
    let mut refine_result = rt
        .block_on(refine_engine.run_goal(&refine_goal, refine_ctx))
        .map_err(|e| anyhow::anyhow!("refinement: {}", e))?;
    loop {
        match &refine_result.status {
            ExecutionStatus::Completed
            | ExecutionStatus::Paused { .. }
            | ExecutionStatus::ElicitationNeeded { .. } => break,
            ExecutionStatus::WaitingForInput { .. } => {
                let session = rt
                    .block_on(refine_engine.get_session(&refine_result.session_id))
                    .map_err(|e| anyhow::anyhow!("get session: {}", e))?
                    .ok_or_else(|| anyhow::anyhow!("session not found"))?;
                let questions: Vec<tddy_core::ClarificationQuestion> = session
                    .context
                    .get_sync("pending_questions")
                    .ok_or_else(|| anyhow::anyhow!("no pending questions"))?;
                let answers = plain::read_answers_plain(&questions).context("read answers")?;
                let mut updates = std::collections::HashMap::new();
                updates.insert("answers".to_string(), serde_json::json!(answers));
                rt.block_on(
                    refine_engine.update_session_context(&refine_result.session_id, updates),
                )
                .map_err(|e| anyhow::anyhow!("update session: {}", e))?;
                refine_result = rt
                    .block_on(refine_engine.run_session(&refine_result.session_id))
                    .map_err(|e| anyhow::anyhow!("run session: {}", e))?;
            }
            ExecutionStatus::Error(msg) => anyhow::bail!("Refinement error: {}", msg),
        }
    }
    Ok(())
}

/// Read feature description. Uses --prompt if set; otherwise stdin.
fn read_feature_input(args: &Args) -> anyhow::Result<String> {
    if let Some(ref p) = args.prompt {
        return Ok(p.clone());
    }
    let mut buf = String::new();
    io::stdin().lock().read_to_string(&mut buf)?;
    Ok(buf)
}

/// Entry point for remote-codebase mode.
///
/// Validates that `--remote-daemon-url` is set, then contacts the relay daemon to enumerate
/// available tools, starts or reuses a remote session, and prepares the workflow context.
///
/// # Current implementation
/// This v1 implementation validates the required flags and attempts to contact the relay daemon
/// via `tddy-tools remote list-tools`. A real daemon connection failure produces a meaningful
/// error message. The full session bootstrap (start-session → connect-session → run_goal) is
/// tracked in the feature backlog.
// TODO: implement full session bootstrap: start-session → connect-session → run_goal
pub fn run_remote(fs: &dyn tddy_fs_contract::Fs, args: &Args) -> anyhow::Result<()> {
    let daemon_url = match &args.remote_daemon_url {
        Some(url) => url.clone(),
        None => anyhow::bail!(
            "--remote-daemon-url is required when using --remote mode. \
             Pass the relay daemon URL, e.g. --remote-daemon-url http://192.168.1.10:8765"
        ),
    };

    log::info!("remote mode: connecting to relay daemon at {}", daemon_url);

    // Attempt to contact the relay daemon to validate connectivity.
    // We shell out to `tddy-tools remote list-tools` so the same discovery logic is reused.
    // If the daemon is unreachable, this produces a clear error from tddy-tools.
    let tddy_tools = which_tddy_tools();
    let mut cmd = std::process::Command::new(&tddy_tools);
    cmd.args(["remote", "list-tools"]);
    // Provide a minimal discovery by pointing at the daemon URL's port directly.
    // Parse the port from the URL and write a temporary daemon.json.
    let tmp_relay_dir =
        std::env::temp_dir().join(format!("tddy-remote-relay-{}", std::process::id()));
    let _ = tddy_fs_contract::Fs::create_dir_all(fs, &tmp_relay_dir);
    let port = parse_port_from_url(&daemon_url)?;
    let discovery = serde_json::json!({ "port": port, "pid": 0, "started_at": 0 });
    tddy_fs_contract::Fs::write(
        fs,
        &tmp_relay_dir.join("daemon.json"),
        discovery.to_string().as_bytes(),
    )
    .map_err(|e| anyhow::anyhow!("failed to write relay discovery file: {}", e))?;
    cmd.args(["--base-dir", tmp_relay_dir.to_str().unwrap_or("")]);

    if let Some(token) = &args.remote_session_token {
        cmd.args(["--session-token", token.as_str()]);
    }

    let status = cmd.status().map_err(|e| {
        anyhow::anyhow!(
            "failed to run tddy-tools to contact relay daemon at {}: {}",
            daemon_url,
            e
        )
    })?;

    let _ = tddy_fs_contract::Fs::remove_dir_all(fs, &tmp_relay_dir);

    if !status.success() {
        anyhow::bail!(
            "could not connect to relay daemon at {} — ensure the relay is running and the URL is correct",
            daemon_url
        );
    }

    // TODO: implement full session bootstrap (start-session → connect-session → run_goal)
    anyhow::bail!(
        "remote mode: successfully contacted relay at {} but full session bootstrap is not yet implemented",
        daemon_url
    )
}

/// Resolve the path to the `tddy-tools` binary.
///
/// Looks for a sibling binary next to the running process, then falls back to `PATH`.
fn which_tddy_tools() -> std::path::PathBuf {
    // Check next to the running binary first (installed layout).
    if let Ok(exe) = std::env::current_exe() {
        let sibling = exe.with_file_name("tddy-tools");
        if sibling.exists() {
            return sibling;
        }
    }
    std::path::PathBuf::from("tddy-tools")
}

/// Parse the port number from a URL string (e.g. `http://127.0.0.1:19999` → `19999`).
fn parse_port_from_url(url: &str) -> anyhow::Result<u16> {
    // Strip scheme
    let without_scheme = url.split_once("://").map(|(_, rest)| rest).unwrap_or(url);
    // Take the host:port part (before any path)
    let host_port = without_scheme.split('/').next().unwrap_or(without_scheme);
    // Take the port after the last ':'
    if let Some((_, port_str)) = host_port.rsplit_once(':') {
        port_str
            .parse::<u16>()
            .map_err(|e| anyhow::anyhow!("invalid port in daemon URL {:?}: {}", url, e))
    } else {
        anyhow::bail!(
            "could not parse port from daemon URL {:?} — expected http://host:port format",
            url
        )
    }
}

#[cfg(test)]
mod resume_session_config_tests {
    use super::merge_session_coder_config_for_resume;
    use super::Args;

    #[test]
    fn resume_from_merges_coder_config_from_session_dir() {
        let tmp =
            std::env::temp_dir().join(format!("tddy-resume-config-test-{}", std::process::id()));
        let _ = tddy_fs_testing::Fs::remove_dir_all(&tddy_fs_testing::DiskFs, &tmp);
        tddy_fs_testing::Fs::create_dir_all(&tddy_fs_testing::DiskFs, &tmp)
            .expect("create temp sessions base");

        let sid = "019d105b-ac0f-78d3-9a89-409731145a36";
        let session_dir = tmp.join("sessions").join(sid);
        tddy_fs_testing::Fs::create_dir_all(&tddy_fs_testing::DiskFs, &session_dir)
            .expect("create session dir");
        tddy_fs_testing::Fs::write(
            &tddy_fs_testing::DiskFs,
            &session_dir.join(crate::config::SESSION_CODER_CONFIG_FILE),
            b"agent: cursor\ncursor_agent_path: /persisted/cursor-agent\n",
        )
        .expect("write coder-config.yaml");

        let mut args = Args {
            goal: None,
            session_dir: None,
            tddy_data_dir: None,
            output_dir: None,
            conversation_output: None,
            model: None,
            allowed_tools: None,
            log: None,
            log_level: None,
            agent: None,
            agent_def_path: None,
            provider_route_path: None,
            prompt: None,
            grpc: None,
            session_id: None,
            resume_from: Some(sid.to_string()),
            daemon: false,
            stdio: false,
            host_session_socket: None,
            acp: false,
            livekit_url: None,
            livekit_token: None,
            livekit_room: None,
            livekit_identity: None,
            livekit_api_key: None,
            livekit_api_secret: None,
            livekit_public_url: None,
            web_port: None,
            web_bundle_path: None,
            web_host: None,
            web_public_url: None,
            github_client_id: None,
            github_client_secret: None,
            github_redirect_uri: None,
            github_stub: false,
            github_stub_codes: None,
            mouse: false,
            project_id: None,
            cursor_agent_path: None,
            codex_cli_path: None,
            codex_acp_cli_path: None,
            opencode_cli_path: None,
            codex_oauth_login: false,
            recipe: None,
            remote: false,
            remote_daemon_url: None,
            remote_session_token: None,
            remote_daemon_id: None,
            work_queue_parent: None,
            work_item_id: None,
            work_item_base: None,
        };

        merge_session_coder_config_for_resume(&tddy_fs_testing::DiskFs, &mut args, &tmp)
            .expect("merge");

        assert_eq!(args.agent.as_deref(), Some("cursor"));
        assert_eq!(
            args.cursor_agent_path.as_deref(),
            Some(std::path::Path::new("/persisted/cursor-agent"))
        );

        let _ = tddy_fs_testing::Fs::remove_dir_all(&tddy_fs_testing::DiskFs, &tmp);
    }
}

#[cfg(test)]
mod resume_session_identity_tests {
    use super::assign_default_session_id;
    use super::Args;

    #[test]
    fn resume_from_sets_session_id_when_session_id_absent() {
        let sid = "019d105b-ac0f-78d3-9a89-409731145a36";
        let mut args = Args {
            goal: None,
            session_dir: None,
            tddy_data_dir: None,
            output_dir: None,
            conversation_output: None,
            model: None,
            allowed_tools: None,
            log: None,
            log_level: None,
            agent: Some("claude".to_string()),
            agent_def_path: None,
            provider_route_path: None,
            prompt: None,
            grpc: None,
            session_id: None,
            resume_from: Some(sid.to_string()),
            daemon: false,
            stdio: false,
            host_session_socket: None,
            acp: false,
            livekit_url: None,
            livekit_token: None,
            livekit_room: None,
            livekit_identity: None,
            livekit_api_key: None,
            livekit_api_secret: None,
            livekit_public_url: None,
            web_port: None,
            web_bundle_path: None,
            web_host: None,
            web_public_url: None,
            github_client_id: None,
            github_client_secret: None,
            github_redirect_uri: None,
            github_stub: false,
            github_stub_codes: None,
            mouse: false,
            project_id: None,
            cursor_agent_path: None,
            codex_cli_path: None,
            codex_acp_cli_path: None,
            opencode_cli_path: None,
            codex_oauth_login: false,
            recipe: None,
            remote: false,
            remote_daemon_url: None,
            remote_session_token: None,
            remote_daemon_id: None,
            work_queue_parent: None,
            work_item_id: None,
            work_item_base: None,
        };

        assign_default_session_id(&mut args);

        assert_eq!(args.session_id.as_deref(), Some(sid));
    }
}

#[cfg(test)]
mod session_dir_sync_tests {
    use super::sync_session_dir_from_args;
    use super::Args;

    #[test]
    fn session_dir_derived_from_session_id_when_unset() {
        let tmp =
            std::env::temp_dir().join(format!("tddy-plan-dir-session-test-{}", std::process::id()));
        let _ = tddy_fs_testing::Fs::remove_dir_all(&tddy_fs_testing::DiskFs, &tmp);
        tddy_fs_testing::Fs::create_dir_all(&tddy_fs_testing::DiskFs, &tmp)
            .expect("create temp sessions base");

        let sid = "019d105b-ac0f-78d3-9a89-409731145a36";
        let expected = tmp.join("sessions").join(sid);

        let mut args = Args {
            goal: None,
            session_dir: None,
            tddy_data_dir: None,
            output_dir: None,
            conversation_output: None,
            model: None,
            allowed_tools: None,
            log: None,
            log_level: None,
            agent: Some("claude".to_string()),
            agent_def_path: None,
            provider_route_path: None,
            prompt: None,
            grpc: None,
            session_id: Some(sid.to_string()),
            resume_from: Some(sid.to_string()),
            daemon: false,
            stdio: false,
            host_session_socket: None,
            acp: false,
            livekit_url: None,
            livekit_token: None,
            livekit_room: None,
            livekit_identity: None,
            livekit_api_key: None,
            livekit_api_secret: None,
            livekit_public_url: None,
            web_port: None,
            web_bundle_path: None,
            web_host: None,
            web_public_url: None,
            github_client_id: None,
            github_client_secret: None,
            github_redirect_uri: None,
            github_stub: false,
            github_stub_codes: None,
            mouse: false,
            project_id: None,
            cursor_agent_path: None,
            codex_cli_path: None,
            codex_acp_cli_path: None,
            opencode_cli_path: None,
            codex_oauth_login: false,
            recipe: None,
            remote: false,
            remote_daemon_url: None,
            remote_session_token: None,
            remote_daemon_id: None,
            work_queue_parent: None,
            work_item_id: None,
            work_item_base: None,
        };

        sync_session_dir_from_args(&mut args, &tmp).expect("apply");

        assert_eq!(args.session_dir, Some(expected));

        let _ = tddy_fs_testing::Fs::remove_dir_all(&tddy_fs_testing::DiskFs, &tmp);
    }
}

#[cfg(test)]
mod changeset_agent_resume_tests {
    use super::apply_agent_from_changeset_if_needed;
    use super::Args;
    use serial_test::serial;
    use tddy_core::changeset::{append_session_and_update_state, write_changeset_on, Changeset};
    use tddy_core::WorkflowState;

    /// Backend `agent` should follow the plan session recorded in `changeset.yaml` on resume.
    #[test]
    #[serial]
    fn resume_applies_agent_from_changeset_plan_session() {
        let session_dir =
            std::env::temp_dir().join(format!("tddy-changeset-agent-tests-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&session_dir);
        tddy_fs_testing::Fs::create_dir_all(&tddy_fs_testing::DiskFs, &session_dir)
            .expect("plan dir");

        let mut cs = Changeset::default();
        append_session_and_update_state(
            &mut cs,
            "plan-sess".into(),
            "plan",
            WorkflowState::new("Planned"),
            "cursor",
            None,
        );
        write_changeset_on(&tddy_fs_testing::DiskFs, &session_dir, &cs).expect("write changeset");

        let sid = "019d105b-ac0f-78d3-9a89-409731145a36";
        let mut args = Args {
            goal: None,
            session_dir: Some(session_dir.clone()),
            tddy_data_dir: None,
            output_dir: None,
            conversation_output: None,
            model: None,
            allowed_tools: None,
            log: None,
            log_level: None,
            agent: Some("claude".to_string()),
            agent_def_path: None,
            provider_route_path: None,
            prompt: None,
            grpc: None,
            session_id: Some(sid.to_string()),
            resume_from: Some(sid.to_string()),
            daemon: false,
            stdio: false,
            host_session_socket: None,
            acp: false,
            livekit_url: None,
            livekit_token: None,
            livekit_room: None,
            livekit_identity: None,
            livekit_api_key: None,
            livekit_api_secret: None,
            livekit_public_url: None,
            web_port: None,
            web_bundle_path: None,
            web_host: None,
            web_public_url: None,
            github_client_id: None,
            github_client_secret: None,
            github_redirect_uri: None,
            github_stub: false,
            github_stub_codes: None,
            mouse: false,
            project_id: None,
            cursor_agent_path: None,
            codex_cli_path: None,
            codex_acp_cli_path: None,
            opencode_cli_path: None,
            codex_oauth_login: false,
            recipe: None,
            remote: false,
            remote_daemon_url: None,
            remote_session_token: None,
            remote_daemon_id: None,
            work_queue_parent: None,
            work_item_id: None,
            work_item_base: None,
        };

        apply_agent_from_changeset_if_needed(
            &crate::recipe::RunGit {
                program: tddy_workspace_bins::git_stub::git_program(),
                plumbing: tddy_git_testing::no_git_plumbing(),
            },
            &tddy_fs_testing::disk_fs(),
            &mut args,
        )
        .expect("apply");

        assert_eq!(args.agent.as_deref(), Some("cursor"));

        let _ = std::fs::remove_dir_all(&session_dir);
    }
}

#[cfg(test)]
mod livekit_daemon_path_contract_tests {
    use super::livekit_daemon_workflow_paths;
    use std::ffi::OsStr;

    #[test]
    fn resume_does_not_alias_agent_working_directory_with_session_directory() {
        let base =
            std::env::temp_dir().join(format!("tddy-livekit-path-resume-{}", std::process::id()));
        std::fs::create_dir_all(base.join("sessions")).unwrap();
        let sid = "a97addd3-c31b-442b-a6b0-a63abe99e11d";
        let (working_dir, session_artifact_dir, presenter_dir) =
            livekit_daemon_workflow_paths(&tddy_fs_testing::DiskFs, &base, Some(sid), None);
        assert_eq!(
            session_artifact_dir,
            base.join("sessions").join(sid),
            "artifact dir must be {}/sessions/<id>/ (same contract as gRPC daemon)",
            base.display()
        );
        assert_ne!(working_dir, session_artifact_dir);
        assert_eq!(presenter_dir, Some(session_artifact_dir));
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn new_livekit_session_does_not_use_sessions_subtree_as_agent_working_directory() {
        let base =
            std::env::temp_dir().join(format!("tddy-livekit-path-new-{}", std::process::id()));
        std::fs::create_dir_all(base.join("sessions")).unwrap();
        let (working_dir, artifact, presenter_dir) =
            livekit_daemon_workflow_paths(&tddy_fs_testing::DiskFs, &base, None, None);
        assert_eq!(presenter_dir, Some(artifact.clone()));
        assert_ne!(
            working_dir.parent().and_then(|p| p.file_name()),
            Some(OsStr::new("sessions")),
            "agent working directory must be the repository root, not under .../sessions/"
        );
        let _ = std::fs::remove_dir_all(&base);
    }
}

#[cfg(test)]
mod post_tui_workflow_exit_tests {
    use super::{sync_session_dir_from_args, write_post_tui_workflow_exit, Args};

    fn minimal_args(session_id: &str) -> Args {
        Args {
            goal: None,
            session_dir: None,
            tddy_data_dir: None,
            output_dir: None,
            conversation_output: None,
            model: None,
            allowed_tools: None,
            log: None,
            log_level: None,
            agent: None,
            agent_def_path: None,
            provider_route_path: None,
            prompt: None,
            grpc: None,
            session_id: Some(session_id.to_string()),
            resume_from: None,
            daemon: false,
            stdio: false,
            host_session_socket: None,
            acp: false,
            livekit_url: None,
            livekit_token: None,
            livekit_room: None,
            livekit_identity: None,
            livekit_api_key: None,
            livekit_api_secret: None,
            livekit_public_url: None,
            web_port: None,
            web_bundle_path: None,
            web_host: None,
            web_public_url: None,
            github_client_id: None,
            github_client_secret: None,
            github_redirect_uri: None,
            github_stub: false,
            github_stub_codes: None,
            mouse: false,
            project_id: None,
            cursor_agent_path: None,
            codex_cli_path: None,
            codex_acp_cli_path: None,
            opencode_cli_path: None,
            codex_oauth_login: false,
            recipe: None,
            remote: false,
            remote_daemon_url: None,
            remote_session_token: None,
            remote_daemon_id: None,
            work_queue_parent: None,
            work_item_id: None,
            work_item_base: None,
        }
    }

    /// When the TUI path finishes with `WorkflowComplete(Err(..))` (e.g. green output parse failure),
    /// stderr must still print session id and session dir so the user can open `changeset.yaml`
    /// and inspect the worktree path.
    #[test]
    fn workflow_error_after_tui_includes_session_hint_on_stderr() {
        let tmp = std::env::temp_dir().join(format!("tddy-post-tui-exit-{}", std::process::id()));
        let _ = tddy_fs_testing::Fs::remove_dir_all(&tddy_fs_testing::DiskFs, &tmp);
        tddy_fs_testing::Fs::create_dir_all(&tddy_fs_testing::DiskFs, &tmp).unwrap();

        let sid = "019d105b-ac0f-78d3-9a89-409731145a36";
        let mut args = minimal_args(sid);
        sync_session_dir_from_args(&mut args, &tmp).unwrap();

        let mut out = Vec::new();
        let mut err = Vec::new();
        write_post_tui_workflow_exit(
            Some(Err(
                "output parsing failed: malformed output: Agent finished without calling tddy-tools submit for goal 'green'"
                    .into(),
            )),
            &args,
            &mut out,
            &mut err,
        )
        .unwrap();

        let _ = tddy_fs_testing::Fs::remove_dir_all(&tddy_fs_testing::DiskFs, &tmp);

        let err_s = String::from_utf8(err).expect("utf8 stderr");
        assert!(
            err_s.contains("Workflow error:"),
            "expected workflow error line, got: {:?}",
            err_s
        );
        assert!(
            err_s.contains("Session:") && err_s.contains("Session dir:"),
            "stderr must include Session and Session dir when workflow returns Err; got: {:?}",
            err_s
        );
        assert!(
            err_s.contains(sid),
            "stderr should mention session id {}; got {:?}",
            sid,
            err_s
        );
    }
}

#[cfg(test)]
mod start_goal_for_session_continue_contract_tests {
    use std::sync::Arc;
    use tddy_core::changeset::{Changeset, StateTransition};
    use tddy_core::start_goal_for_session_continue;
    use tddy_core::workflow::ids::WorkflowState;
    use tddy_core::{GoalId, WorkflowRecipe};
    use tddy_workflow_recipes::{BugfixRecipe, TddRecipe};

    fn failed_after_green_implementing_tdd() -> Changeset {
        let mut cs = Changeset::default();
        cs.state.current = WorkflowState::new("Failed");
        cs.state.history = vec![
            StateTransition {
                state: WorkflowState::new("RedTestsReady"),
                at: "t1".into(),
            },
            StateTransition {
                state: WorkflowState::new("GreenImplementing"),
                at: "t2".into(),
            },
            StateTransition {
                state: WorkflowState::new("Failed"),
                at: "t3".into(),
            },
        ];
        cs
    }

    #[test]
    fn tdd_failed_after_green_implementing_resumes_green() {
        let recipe: Arc<dyn WorkflowRecipe> = Arc::new(TddRecipe::new(
            tddy_workspace_bins::git_stub::git_program(),
            tddy_git_testing::no_git_plumbing(),
            std::sync::Arc::new(tddy_fs_testing::DiskFs),
        ));
        let g = start_goal_for_session_continue(
            recipe.as_ref(),
            &failed_after_green_implementing_tdd(),
        );
        assert_eq!(g, GoalId::new("green"));
    }

    #[test]
    fn tdd_failed_empty_history_falls_back_to_start_goal() {
        let mut cs = Changeset::default();
        cs.state.current = WorkflowState::new("Failed");
        cs.state.history.clear();
        let recipe: Arc<dyn WorkflowRecipe> = Arc::new(TddRecipe::new(
            tddy_workspace_bins::git_stub::git_program(),
            tddy_git_testing::no_git_plumbing(),
            std::sync::Arc::new(tddy_fs_testing::DiskFs),
        ));
        let g = start_goal_for_session_continue(recipe.as_ref(), &cs);
        assert_eq!(g, GoalId::new("interview"));
    }

    /// `Planning` immediately before `Failed` (e.g. full workflow restarted plan) must not hide
    /// an earlier `GreenImplementing` when choosing the resume goal.
    #[test]
    fn tdd_failed_skips_trailing_planning_for_earlier_green_implementing() {
        let mut cs = Changeset::default();
        cs.state.current = WorkflowState::new("Failed");
        cs.state.history = vec![
            StateTransition {
                state: WorkflowState::new("RedTestsReady"),
                at: "t1".into(),
            },
            StateTransition {
                state: WorkflowState::new("GreenImplementing"),
                at: "t2".into(),
            },
            StateTransition {
                state: WorkflowState::new("Planning"),
                at: "t3".into(),
            },
            StateTransition {
                state: WorkflowState::new("Failed"),
                at: "t4".into(),
            },
        ];
        let recipe: Arc<dyn WorkflowRecipe> = Arc::new(TddRecipe::new(
            tddy_workspace_bins::git_stub::git_program(),
            tddy_git_testing::no_git_plumbing(),
            std::sync::Arc::new(tddy_fs_testing::DiskFs),
        ));
        let g = start_goal_for_session_continue(recipe.as_ref(), &cs);
        assert_eq!(g, GoalId::new("green"));
    }

    #[test]
    fn tdd_failed_skips_trailing_planning_for_earlier_planned() {
        let mut cs = Changeset::default();
        cs.state.current = WorkflowState::new("Failed");
        cs.state.history = vec![
            StateTransition {
                state: WorkflowState::new("Planned"),
                at: "t1".into(),
            },
            StateTransition {
                state: WorkflowState::new("Planning"),
                at: "t2".into(),
            },
            StateTransition {
                state: WorkflowState::new("Failed"),
                at: "t3".into(),
            },
        ];
        let recipe: Arc<dyn WorkflowRecipe> = Arc::new(TddRecipe::new(
            tddy_workspace_bins::git_stub::git_program(),
            tddy_git_testing::no_git_plumbing(),
            std::sync::Arc::new(tddy_fs_testing::DiskFs),
        ));
        let g = start_goal_for_session_continue(recipe.as_ref(), &cs);
        assert_eq!(g, GoalId::new("acceptance-tests"));
    }

    /// Manual `changeset.yaml` edits often append the right `history` tail but leave `current`
    /// stale (e.g. still `Planning`). Resume must not use `next_goal_for_state(current)` in that case.
    #[test]
    fn tdd_history_tail_failed_resumes_green_even_when_current_stale_planning() {
        let mut cs = Changeset::default();
        cs.state.current = WorkflowState::new("Planning");
        cs.state.history = vec![
            StateTransition {
                state: WorkflowState::new("RedTestsReady"),
                at: "t1".into(),
            },
            StateTransition {
                state: WorkflowState::new("GreenImplementing"),
                at: "t2".into(),
            },
            StateTransition {
                state: WorkflowState::new("Failed"),
                at: "t3".into(),
            },
        ];
        let recipe: Arc<dyn WorkflowRecipe> = Arc::new(TddRecipe::new(
            tddy_workspace_bins::git_stub::git_program(),
            tddy_git_testing::no_git_plumbing(),
            std::sync::Arc::new(tddy_fs_testing::DiskFs),
        ));
        let g = start_goal_for_session_continue(recipe.as_ref(), &cs);
        assert_eq!(g, GoalId::new("green"));
    }

    #[test]
    fn tdd_green_implementing_not_failed_uses_next_goal() {
        let mut cs = Changeset::default();
        cs.state.current = WorkflowState::new("GreenImplementing");
        cs.state.history.push(StateTransition {
            state: WorkflowState::new("GreenImplementing"),
            at: "t".into(),
        });
        let recipe: Arc<dyn WorkflowRecipe> = Arc::new(TddRecipe::new(
            tddy_workspace_bins::git_stub::git_program(),
            tddy_git_testing::no_git_plumbing(),
            std::sync::Arc::new(tddy_fs_testing::DiskFs),
        ));
        let g = start_goal_for_session_continue(recipe.as_ref(), &cs);
        assert_eq!(g, GoalId::new("green"));
    }

    #[test]
    fn bugfix_failed_after_reproducing_resumes_reproduce() {
        let mut cs = Changeset::default();
        cs.state.current = WorkflowState::new("Failed");
        cs.state.history = vec![
            StateTransition {
                state: WorkflowState::new("Reproducing"),
                at: "t1".into(),
            },
            StateTransition {
                state: WorkflowState::new("Failed"),
                at: "t2".into(),
            },
        ];
        let recipe: Arc<dyn WorkflowRecipe> = Arc::new(BugfixRecipe::new(
            tddy_workspace_bins::git_stub::git_program(),
            tddy_git_testing::no_git_plumbing(),
            std::sync::Arc::new(tddy_fs_testing::DiskFs),
        ));
        let g = start_goal_for_session_continue(recipe.as_ref(), &cs);
        assert_eq!(g, GoalId::new("reproduce"));
    }
}

#[cfg(test)]
mod recipe_value_parser_tests {
    use crate::run::{CoderArgs, DemoArgs};
    use clap::Parser;

    /// `#workqueue` 1/14: the `pr-stack` recipe and its aliases are removed, so `--recipe` refuses
    /// every one of their names.
    #[test]
    fn the_recipe_flag_offers_no_stack_recipe() {
        for recipe in ["pr-stack", "plan-pr-stack", "orchestrate-pr-stack"] {
            // When
            let coder = CoderArgs::try_parse_from(["tddy-coder", "--recipe", recipe]);
            let demo = DemoArgs::try_parse_from(["tddy-demo", "--recipe", recipe]);

            // Then
            assert!(coder.is_err(), "tddy-coder still accepts --recipe {recipe}");
            assert!(demo.is_err(), "tddy-demo still accepts --recipe {recipe}");
        }
    }

    /// `#workqueue` 1/14: seeding a stack from an existing session's branch goes with the recipe.
    #[test]
    fn the_cli_has_no_stack_seed_flag() {
        // When
        let parsed =
            CoderArgs::try_parse_from(["tddy-coder", "--stack-seed-base-session", "a-session"]);

        // Then
        assert!(
            parsed.is_err(),
            "tddy-coder still accepts --stack-seed-base-session"
        );
    }
}

#[cfg(test)]
mod waiting_for_input_pending_questions_tests {
    //! Unit tests: `waiting_for_input_has_pending_questions` — the predicate the plain CLI uses
    //! to distinguish a genuine clarification pause from `FreePromptingRecipe`'s "Continue with
    //! no graph successor" pause (which never sets `pending_questions`).
    //!
    //! Feature: docs/ft/coder/1-WIP/PRD-2026-07-01-plain-mode-free-prompting-completion.md
    //! Changeset: docs/dev/1-WIP/2026-07-01-plain-mode-free-prompting-completion.md

    use super::waiting_for_input_has_pending_questions;
    use tddy_core::workflow::context::Context;
    use tddy_core::{ClarificationQuestion, QuestionOption};

    fn a_clarification_question() -> ClarificationQuestion {
        ClarificationQuestion {
            header: "Scope".to_string(),
            question: "Which auth method?".to_string(),
            options: vec![QuestionOption {
                label: "OAuth".to_string(),
                description: String::new(),
            }],
            multi_select: false,
            allow_other: true,
        }
    }

    /// No `pending_questions` key at all — the "Continue with no successor" pause case.
    #[test]
    fn returns_false_when_pending_questions_is_absent() {
        // Given
        let context = Context::new();

        // Then
        assert!(
            !waiting_for_input_has_pending_questions(&context),
            "a context with no pending_questions key must not be treated as clarification-pending"
        );
    }

    /// A non-empty `pending_questions` — the genuine clarification-request case.
    #[test]
    fn returns_true_when_pending_questions_is_non_empty() {
        // Given
        let context = Context::new();
        context.set_sync("pending_questions", vec![a_clarification_question()]);

        // Then
        assert!(
            waiting_for_input_has_pending_questions(&context),
            "a context with a non-empty pending_questions vec must be treated as clarification-pending"
        );
    }

    /// An empty `pending_questions` vec — defensive edge case: presence of the key alone must
    /// not be enough, since `BackendInvokeTask` only ever sets it when non-empty; a future
    /// producer setting an empty vec by mistake must not be mistaken for a real question.
    #[test]
    fn returns_false_when_pending_questions_is_an_empty_vec() {
        // Given
        let context = Context::new();
        context.set_sync("pending_questions", Vec::<ClarificationQuestion>::new());

        // Then
        assert!(
            !waiting_for_input_has_pending_questions(&context),
            "an empty pending_questions vec must not be treated as clarification-pending"
        );
    }
}

#[cfg(test)]
mod standalone_auth_flow_declaration_tests {
    //! The standalone web server's `/api/config` declares exactly the sign-in flow
    //! `build_auth_service_entry` registers — never one it does not serve.
    use super::*;

    fn an_empty_args() -> Args {
        // `Args` has no `Default`; clap's own default parse is the one place that produces a
        // complete value without naming every field.
        use clap::Parser;
        Args::from(super::CoderArgs::parse_from(["tddy-coder"]))
    }

    fn args_with_a_stub_provider() -> Args {
        Args {
            github_stub: true,
            ..an_empty_args()
        }
    }

    fn args_with_only_stub_codes() -> Args {
        Args {
            github_stub_codes: Some("test-code:octocat".to_string()),
            ..an_empty_args()
        }
    }

    fn args_with_a_confidential_client() -> Args {
        Args {
            github_client_id: Some("Iv1.confidential".to_string()),
            github_client_secret: Some("shh".to_string()),
            ..an_empty_args()
        }
    }

    fn args_with_a_client_id_and_no_secret() -> Args {
        Args {
            github_client_id: Some("Iv1.public".to_string()),
            ..an_empty_args()
        }
    }

    fn declared_auth_flow(args: &Args) -> Option<String> {
        build_client_config(args).auth_flow
    }

    fn registers_an_auth_service(args: &Args) -> bool {
        build_auth_service_entry(args).is_some()
    }

    #[test]
    fn a_stub_provider_is_declared_as_the_redirect_flow() {
        // Given
        let args = args_with_a_stub_provider();

        // When
        let declared = declared_auth_flow(&args);

        // Then
        assert!(registers_an_auth_service(&args));
        assert_eq!(declared.as_deref(), Some("redirect"));
    }

    #[test]
    fn stub_codes_alone_are_declared_as_the_redirect_flow() {
        // Given
        let args = args_with_only_stub_codes();

        // When
        let declared = declared_auth_flow(&args);

        // Then
        assert!(registers_an_auth_service(&args));
        assert_eq!(declared.as_deref(), Some("redirect"));
    }

    #[test]
    fn a_confidential_client_is_declared_as_the_redirect_flow() {
        // Given
        let args = args_with_a_confidential_client();

        // When
        let declared = declared_auth_flow(&args);

        // Then
        assert!(registers_an_auth_service(&args));
        assert_eq!(declared.as_deref(), Some("redirect"));
    }

    #[test]
    fn a_client_id_without_a_secret_registers_and_declares_no_sign_in() {
        // Given
        let args = args_with_a_client_id_and_no_secret();

        // When
        let declared = declared_auth_flow(&args);

        // Then
        assert!(!registers_an_auth_service(&args));
        assert_eq!(declared, None);
    }

    #[test]
    fn no_github_args_register_and_declare_no_sign_in() {
        // Given
        let args = an_empty_args();

        // When
        let declared = declared_auth_flow(&args);

        // Then
        assert!(!registers_an_auth_service(&args));
        assert_eq!(declared, None);
    }
}
