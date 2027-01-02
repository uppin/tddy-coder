//! tddy-tools: Generic tool calling handler for tddy-coder.
//!
//! - CLI mode (default): `submit` and `ask` subcommands relay to tddy-coder via Unix socket
//! - MCP mode (`--mcp`): Retains approval_prompt MCP server for backwards compatibility

use std::sync::Arc;

use anyhow::Result;
use clap::Parser;
use rmcp::ServiceExt;
use tddy_room_client::RoomConnector;
use tddy_tool_engine::agent_tool_defs::agent_tool_defs;
use tddy_tools::server::PermissionServer;
use tddy_tools::{
    cli, index_client, monitor_cli, notify_cli, pty_relay, remote_cli, rename_session_cli,
    report_cli, send_cli, session_hook,
};
use tddy_workflow_recipes::schema::EmbeddedGoalSchemas;

mod build_engine;

use build_engine::local_build_engine;
use build_engine::SocketToolcallRelay;

#[derive(Parser)]
#[command(name = "tddy-tools")]
#[command(
    about = "Generic tool calling handler for tddy-coder: submit structured output, ask questions, or run MCP server"
)]
struct Args {
    /// Run as MCP server (stdio transport). Used by Claude Code --permission-prompt-tool.
    #[arg(long)]
    mcp: bool,

    /// The session's toolcall socket. Without it the session is found through `--session-file` or
    /// session-naming environment variables.
    #[arg(long, global = true)]
    socket: Option<std::path::PathBuf>,

    /// Explicit path to a per-session pointer file (`<tddy_home>/sessions/<id>/session.json`),
    /// read directly without walking ancestor directories.
    #[arg(long, global = true)]
    session_file: Option<std::path::PathBuf>,

    #[command(subcommand)]
    subcommand: Option<Subcommand>,
}

#[derive(Parser)]
enum Subcommand {
    /// Submit structured output. Validates against schema, relays to tddy-coder.
    Submit(cli::SubmitArgs),

    /// Ask clarification questions. Blocks until user answers in TUI.
    Ask(cli::AskArgs),

    /// Start a session in this session's project, linked to it (grill-me handoff): StartSession's arguments.
    SpawnConversation(cli::SpawnConversationArgs),

    /// Read a conversation's start by `start_id`.
    SpawnConversationStatus(cli::SpawnConversationStatusArgs),

    /// Cancel a conversation's start by `start_id`.
    SpawnConversationCancel(cli::SpawnConversationCancelArgs),

    /// List every tool available to the session as JSON (web Inspector → Tools panel).
    ListTools(cli::ListToolsArgs),

    /// Invoke a single session tool by name with JSON `--data` (web Inspector → Tools "invoke").
    CallTool(cli::CallToolArgs),

    /// Transition the workflow state machine to another goal (agent-driven orchestration).
    /// Relays to tddy-coder; returns the next goal's instructions (or a rejection).
    Transition(cli::TransitionArgs),

    /// Output JSON schema for a goal. Use -o to write to file.
    GetSchema(cli::GetSchemaArgs),

    /// List registered workflow goals (JSON on stdout).
    ListSchemas(cli::ListSchemasArgs),

    /// Merge JSON into the active workflow session context (requires TDDY_SESSION_DIR / TDDY_WORKFLOW_SESSION_ID).
    SetSessionContext(cli::SetSessionContextArgs),

    /// Merge workflow/demo fields into changeset.yaml (validated JSON, atomic write).
    PersistChangesetWorkflow(cli::PersistChangesetWorkflowArgs),

    /// List action manifests (`actions/*.yaml`) for a session directory (machine-readable JSON).
    ListActions(cli::ListActionsArgs),

    /// Invoke a session action by id with JSON arguments (`--data`).
    InvokeAction(cli::InvokeActionArgs),

    /// List build targets from `BUILD.yaml` manifests (machine-readable JSON).
    BuildList(tddy_bsp::build_cli::BuildListArgs),

    /// Build a target from a `BUILD.yaml` manifest.
    Build(tddy_bsp::build_cli::BuildArgs),

    /// Spawn a command in a PTY and relay keyboard+output — same wiring as the daemon uses
    /// for claude-cli sessions. Also start/connect to daemon sessions (including sandbox):
    /// `pty-relay --daemon-url URL --project-id ID --sandbox`
    /// Example: tddy-tools pty-relay -- claude --model opus
    PtyRelay(Box<pty_relay::PtyRelayArgs>),

    /// Remote codebase mode helpers: list-tools, etc.
    Remote(remote_cli::RemoteArgs),

    /// Report granular session activity status to the daemon (invoked by Claude Code hooks).
    /// Reads hook event JSON from stdin; fails quietly — always exits 0.
    SessionHook(session_hook::SessionHookArgs),

    /// Notify the operator in the agent's own words: a title, an optional markdown body (`-` reads
    /// stdin), a level and a sound flag. Reads the session from the environment a daemon-launched
    /// session is given; exits non-zero with the reason when the daemon refuses or is unreachable.
    Notify(notify_cli::NotifyArgs),

    /// Name the session this agent runs in, as the operator sees it in the web UI and in Telegram
    /// alerts; an empty name clears it. Reads the session from the environment a daemon-launched
    /// session is given; exits non-zero with the reason when the daemon refuses or is unreachable.
    RenameSession(rename_session_cli::RenameSessionArgs),

    /// git's `GIT_SSH_COMMAND` in a session: asks the session's host to make the SSH key usable
    /// (its owner unlocks a locked key in their inbox), then runs `ssh -o BatchMode=yes` with git's
    /// arguments. Exits non-zero naming the key when it cannot be used.
    GitSsh(tddy_tools::git_ssh::GitSshArgs),

    /// Stream your session watches as one JSON object per stdout line, for Claude Code's `Monitor`:
    /// creates a watch (or attaches to one with `--watch`), prints each matched event as it happens,
    /// exits 0 once every streamed watch has ended and non-zero after an `error` line.
    Monitor(monitor_cli::MonitorArgs),

    /// Send another session of your project a message it reads when it next looks — nothing is
    /// typed into its terminal (`--to <session-id>`, `--reply-to <message-id>`, text or `-` for
    /// stdin). Prints the message's id as JSON; exits non-zero with the reason when refused.
    Send(send_cli::SendArgs),

    /// Report your progress to your own work item — a status line (`--status`), a note for its change
    /// log (`--note`) and badges (`--badge key=text:tone`) — with `--queue <owner-session-id>` and
    /// `--item <id>`. Exits non-zero, naming why, when the queue's host did not take it.
    Report(report_cli::ReportArgs),

    /// Enumerate the models an agent supports (JSON on stdout). Queries the underlying agent
    /// command where possible (cursor `--list-models`, ACP `available_models`), else a curated list.
    ListModels(tddy_tools::list_models::ListModelsArgs),

    /// Rust code analysis: coverage, CRAP report, duplicate-tests.
    Analyze(tddy_code_analysis::analyze_cli::AnalyzeArgs),

    /// Plan-driven Rust refactoring via rust-analyzer (through tddy-lsp).
    Restructure(tddy_code_restructuring::restructure_cli::RestructureArgs),

    /// Install, list and remove Zed extensions under `<tddy data dir>/extensions`.
    Extensions(tddy_zed_extensions::cli::ExtensionsArgs),
}

/// Initialise logging. When `TDDY_TOOLS_LOG_FILE` is set (e.g. by the sandbox runner, which points
/// it at the session egress dir), env_logger writes to that file — append mode — so an in-jail
/// `--mcp` server's logs (including specialized-subagent HTTP activity) are persisted where the
/// host can read them, instead of vanishing into the parent process's captured stderr. Otherwise
/// logs go to stderr as before. Never panics: a file that can't be opened falls back to stderr.
/// The `TDDY_TOOLS_LOG_FILE` sink: appends each record through the filesystem
/// port (one append per record, as the recorder in `tddy-acp-stub` writes), so the
/// held-open descriptor the pipe target used to keep is gone.
struct LogFile(std::path::PathBuf);

impl LogFile {
    fn open(path: &std::ffi::OsStr) -> std::io::Result<Self> {
        let path = std::path::PathBuf::from(path);
        // Opening is what proves the file can be appended to.
        tddy_fs::Fs::append(&tddy_fs::DiskFs, &path, b"")?;
        Ok(Self(path))
    }
}

impl std::io::Write for LogFile {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        tddy_fs::Fs::append(&tddy_fs::DiskFs, &self.0, buf)?;
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// Where `env_logger` sends log records for this process.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum LogDestination {
    /// Records are appended to `TDDY_TOOLS_LOG_FILE`.
    File,
    /// Records go to stderr (either `TDDY_TOOLS_LOG_FILE` is unset or could not be opened).
    Stderr,
}

fn init_logging() -> LogDestination {
    let mut destination = LogDestination::Stderr;
    let mut builder =
        env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("warn"));
    if let Some(path) = std::env::var_os("TDDY_TOOLS_LOG_FILE") {
        if !path.is_empty() {
            match LogFile::open(&path) {
                Ok(file) => {
                    builder.target(env_logger::Target::Pipe(Box::new(file)));
                    destination = LogDestination::File;
                }
                Err(e) => {
                    eprintln!("tddy-tools: cannot open TDDY_TOOLS_LOG_FILE {path:?}: {e}; logging to stderr");
                }
            }
        }
    }
    let _ = builder.try_init();
    destination
}

/// Report a startup refusal before exiting: writes `message` to `TDDY_TOOLS_LOG_FILE` (when
/// `destination` is [`LogDestination::File`]) and prints it once to stderr.
fn report_startup_refusal(destination: LogDestination, message: &str) {
    if destination == LogDestination::File {
        log::error!(target: "tddy_tools::startup", "{message}");
        log::logger().flush();
    }
    eprintln!("{message}");
}

/// The room transport this build joins rooms through. This binary is the only place that knows it
/// is LiveKit: the libraries it calls take a [`RoomConnector`].
fn room_connector() -> Arc<dyn RoomConnector> {
    Arc::new(tddy_livekit::room_connector::LiveKitRoomConnector)
}

/// The installed Zed extensions' languages, registered after the built-ins for a cold
/// `restructure`, and the verifies of the same languages for a `verify`. A grammar that does not
/// load is said once on stderr, naming its extension and grammar, and leaves every other language
/// working (`#reshape` extension-outline, R8).
///
/// A cold run starts no language server for a verify, so these verifies judge by the grammar's parse
/// alone; the warm index daemon also compares the servers' diagnostics.
fn installed_languages() -> Result<index_client::ColdLanguages> {
    use tddy_zed_extensions::InstalledExtensions;
    let mut supports = tddy_code_restructuring::SupportRegistry::new();
    let loaded = supports.register_installed(
        std::sync::Arc::new(tddy_fs::DiskFs),
        &tddy_zed_extensions::ExtensionsDir::resolve()?,
    )?;
    for failure in &loaded.failures {
        eprintln!("restructure: {failure}");
    }
    let verifies = tddy_zed_extensions::ExtensionVerify::for_languages(&loaded.supports, &[]);
    Ok(index_client::ColdLanguages { supports, verifies })
}

fn main() {
    let log_dest = init_logging();

    // The task source behind session actions: fresh registries from this process, one per
    // session dir, so `wait` / `stop` reuse the one `start` spawned the job on.
    tddy_core::session_actions::runtime::set_tasks_factory(std::sync::Arc::new(
        tddy_task::TaskRegistryFactory,
    ));
    tddy_core::session_actions::runtime::set_action_runtime(std::sync::Arc::new(
        tddy_actions::ProcessRuntime,
    ));

    let args = match Args::try_parse() {
        Ok(args) => args,
        Err(err) => {
            if err.use_stderr() {
                let code = err.exit_code();
                report_startup_refusal(log_dest, &format!("tddy-tools: {err}"));
                std::process::exit(code);
            } else {
                err.exit();
            }
        }
    };
    // The session this process reports to, found as `tddy_tools::session_source` orders: `--socket`,
    // `--session-file`, then session-naming environment variables. A command that needs one and
    // finds none says so itself; a pointer that cannot be read
    // stops everything, never skipped. Adopted here, before the runtime starts any thread, because
    // adopting writes this process's environment.
    match tddy_tools::session_source::resolve_current_session_with_file(
        &tddy_fs::DiskFs,
        args.socket.as_deref(),
        args.session_file.as_deref(),
    ) {
        Ok(session) => tddy_tools::session_source::adopt_session(&session),
        Err(tddy_tools::session_source::SessionNotFound::Nowhere { .. }) => {}
        Err(unreadable) => {
            report_startup_refusal(log_dest, &format!("tddy-tools: {unreadable}"));
            std::process::exit(1);
        }
    }

    let runtime = match tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
    {
        Ok(runtime) => runtime,
        Err(err) => {
            report_startup_refusal(log_dest, &format!("tddy-tools: {err}"));
            std::process::exit(1);
        }
    };
    if let Err(err) = runtime.block_on(run(args, log_dest)) {
        report_startup_refusal(log_dest, &format!("tddy-tools: {err:?}"));
        std::process::exit(1);
    }
}

async fn run(args: Args, log_dest: LogDestination) -> Result<()> {
    let connector = room_connector();
    // Once, before a build action spawns its jail on this host's backend.
    let _ = tddy_daemon_sandbox_whole::install_platform_sandbox_backend();
    // Once, before anything dispatches: the toolcall relay speaks this framing over its socket.
    tddy_core::toolcall::install_stdio_framing(tddy_stdio::framing())
        .expect("the stdio framing is installed once, at startup");
    tddy_session_tool_client::install_stdio_framing(tddy_stdio::framing())
        .expect("the stdio framing is installed once, at startup");

    // Once, before anything dispatches: a split session's tool calls, roster and conversation calls
    // all join their room through the tool client's transport.
    tddy_session_tool_client::install_room_connector(Arc::clone(&connector))
        .expect("the room transport is installed once, at startup");

    // Once, before anything asks the session's daemon or follows the roster: the way to it.
    tddy_tools::session_ports::install_session_tool_client(Arc::new(
        tddy_session_tool_client::SessionToolFacilitatingDaemon,
    ))
    .expect("the session tool client is installed once, at startup");

    // Once, before anything opens a conversation with an agent defined in this process.
    tddy_tools::session_ports::install_defined_agents(Arc::new(
        tddy_discovery::subagent::QueuedDefinedAgents::default(),
    ))
    .expect("the defined-agent runner is installed once, at startup");

    // Once, before anything asks the session's host or reads a session directory's actions.
    let disk: Arc<dyn tddy_fs::Fs> = Arc::new(tddy_fs::DiskFs);
    tddy_tools::host_ports::install_host_ports(tddy_tools::host_ports::HostPorts {
        toolcall: Arc::new(tddy_toolcall::toolcall::SocketToolcallClient::new(
            Arc::clone(&disk),
        )),
        session_actions: Arc::new(tddy_core::session_actions::FsSessionActionEngine::new(disk)),
    })
    .expect("the host ports are installed once, at startup");

    if args.mcp {
        return run_mcp_server().await;
    }

    match args.subcommand {
        Some(Subcommand::Submit(s)) => {
            cli::run_submit(&tddy_fs::DiskFs, &EmbeddedGoalSchemas, s).await?
        }
        Some(Subcommand::Ask(s)) => cli::run_ask(&tddy_fs::DiskFs, s).await?,
        Some(Subcommand::SpawnConversation(s)) => {
            cli::run_spawn_conversation(&tddy_fs::DiskFs, s).await?
        }
        Some(Subcommand::SpawnConversationStatus(s)) => {
            cli::run_spawn_conversation_status(&tddy_fs::DiskFs, s).await?
        }
        Some(Subcommand::SpawnConversationCancel(s)) => {
            cli::run_spawn_conversation_cancel(&tddy_fs::DiskFs, s).await?
        }
        Some(Subcommand::ListTools(s)) => cli::run_list_tools(
            &(std::sync::Arc::new(tddy_fs::DiskFs) as std::sync::Arc<dyn tddy_fs::Fs>),
            agent_tool_defs(),
            s,
        )?,
        Some(Subcommand::CallTool(s)) => {
            cli::run_call_tool(
                &(std::sync::Arc::new(tddy_fs::DiskFs) as std::sync::Arc<dyn tddy_fs::Fs>),
                agent_tool_defs(),
                s,
            )
            .await?
        }
        Some(Subcommand::Transition(s)) => cli::run_transition(&tddy_fs::DiskFs, s).await?,
        Some(Subcommand::GetSchema(s)) => {
            cli::run_get_schema(&tddy_fs::DiskFs, &EmbeddedGoalSchemas, s)?
        }
        Some(Subcommand::ListSchemas(s)) => cli::run_list_schemas(&EmbeddedGoalSchemas, s)?,
        Some(Subcommand::SetSessionContext(s)) => {
            cli::run_set_session_context(&tddy_fs::DiskFs, s)?
        }
        Some(Subcommand::PersistChangesetWorkflow(s)) => {
            cli::run_persist_changeset_workflow(&tddy_fs::DiskFs, &EmbeddedGoalSchemas, s)?
        }
        Some(Subcommand::ListActions(s)) => cli::run_list_actions(s).await?,
        Some(Subcommand::InvokeAction(s)) => cli::run_invoke_action(s).await?,
        Some(Subcommand::BuildList(s)) => {
            tddy_bsp::build_cli::run_build_list(local_build_engine()?, &SocketToolcallRelay, s)
                .await?
        }
        Some(Subcommand::Build(s)) => {
            tddy_bsp::build_cli::run_build(
                local_build_engine()?,
                std::sync::Arc::new(tddy_build_plugins::plugin_registry()),
                &SocketToolcallRelay,
                s,
            )
            .await?
        }
        Some(Subcommand::PtyRelay(s)) => {
            tddy_terminal_rpc::pty_relay::run_pty_relay(
                s.into_config(),
                connector,
                std::sync::Arc::new(tddy_task::TaskRegistryFactory)
                    as std::sync::Arc<dyn tddy_task_contract::TasksFactory>,
                std::sync::Arc::new(tddy_pty::NativePtySpawner),
            )
            .await?
        }
        Some(Subcommand::Remote(s)) => remote_cli::run_remote(&tddy_fs::DiskFs, s).await?,
        Some(Subcommand::SessionHook(s)) => session_hook::run_session_hook(s).await,
        Some(Subcommand::Notify(s)) => notify_cli::run_notify(s).await?,
        Some(Subcommand::RenameSession(s)) => rename_session_cli::run_rename_session(s).await?,
        Some(Subcommand::GitSsh(s)) => {
            std::process::exit(tddy_tools::git_ssh::run_git_ssh(s).await)
        }
        Some(Subcommand::Monitor(s)) => std::process::exit(monitor_cli::run_monitor(s).await),
        Some(Subcommand::Send(s)) => std::process::exit(send_cli::run_send(s).await),
        Some(Subcommand::Report(s)) => std::process::exit(report_cli::run_report(s).await),
        Some(Subcommand::ListModels(s)) => {
            tddy_tools::list_models::run_list_models(
                &s,
                &agent_models_catalog(&s)?,
                &tddy_core::adapters::LaunchAdapters::builtin(),
            )
            .await?
        }
        Some(Subcommand::Analyze(s)) => tddy_code_analysis::analyze_cli::run(s, &tddy_fs::DiskFs)?,
        Some(Subcommand::Restructure(s)) => {
            // The git every restructure runs, resolved here — the one subcommand that needs it
            // (`TDDY_GIT_BIN` when set, else `git` on `PATH`) — and handed on unopened. A
            // subcommand that never runs git (`list-models`, the MCP server) does not require a
            // usable git: a daemon that spawns this binary as another OS user hands a
            // runfiles-relative `TDDY_GIT_BIN` a user's home cannot resolve, and the probe must
            // still work.
            let git = tddy_git_exec::resolved_git_program()
                .map_err(|err| anyhow::anyhow!("cannot resolve git: {err}"))?;
            index_client::run_restructure(
                &(std::sync::Arc::new(tddy_fs::DiskFs) as std::sync::Arc<dyn tddy_fs::Fs>),
                s,
                installed_languages,
                std::sync::Arc::new(tddy_task::TaskRegistryFactory)
                    as std::sync::Arc<dyn tddy_task_contract::TasksFactory>,
                git,
            )
            .await?
        }
        Some(Subcommand::Extensions(s)) => {
            tddy_zed_extensions::cli::run(std::sync::Arc::new(tddy_fs::DiskFs), s).await?
        }
        None => {
            report_startup_refusal(log_dest, "Error: missing subcommand. Use --help for usage.");
            std::process::exit(2);
        }
    }
    Ok(())
}

async fn run_mcp_server() -> Result<()> {
    // The spawn seed is parsed before anything is served, and an unparseable value fails the start.
    // `SpecializedAgentDef` is `deny_unknown_fields`, so a `tddy-tools` older than the daemon that
    // wrote `TDDY_SUBAGENTS_JSON` lands here — and serving on with an empty seed would hand the
    // main agent back every tool the session's agents took over, with no line anywhere naming the
    // cause. A security control that turns itself off on version skew is worse than one that
    // refuses to start.
    let seed = tddy_tools::session_agents::subagents_from_env().map_err(|e| anyhow::anyhow!(e))?;
    log::info!(
        target: "tddy_tools::server",
        "spawn seed carries {} specialized agent def(s)",
        seed.len()
    );
    // The roster the spawning daemon already read, when it handed one over: applied as a frame
    // would be, so the first answer is right even if the stream is slow, and refused like the def
    // seed when it does not decode — a start the daemon meant to carry a roster must not quietly
    // run without it.
    if let Some(roster) =
        tddy_tools::session_agents::roster_seed_from_env().map_err(|e| anyhow::anyhow!(e))?
    {
        log::info!(
            target: "tddy_tools::server",
            "spawn hands over roster rev {} with {} agent(s)",
            roster.rev,
            roster.agents.len()
        );
        tddy_tools::session_agents::session_agent_roster().apply_snapshot(roster);
    }
    // Follow the session's agent roster for as long as this process serves MCP, telling the main
    // agent to re-list its tools on every revision (docs/ft/daemon/session-agent-roster.md § The
    // roster stream) — and wait for its first snapshot **before** serving. A client builds its tool
    // pool from its first `tools/list`, asked the moment the handshake completes; answered before
    // the roster was known, that list could not reach the session's agents and still offered every
    // tool they took over (session 01a0f089: a host-run agent told to "ask Gemma" found no way to).
    let announcer =
        std::sync::Arc::new(tddy_tools::tool_list_announcer::ToolListAnnouncer::default());
    let announces = announcer.clone();
    tddy_tools::session_agents::follow_session_agent_roster(move || announces.announce()).await;
    announcer.serving_starts();
    // Keep the agent's session token alive while this server runs: it lives 24 h and the agent has
    // no other way to get a new one (orchestrator 01a20f10 lost every tool when it expired).
    let _token_renewal = tddy_session_tool_client::session_token::spawn_session_token_renewal();
    let service = PermissionServer::new(std::sync::Arc::new(tddy_fs::DiskFs), agent_tool_defs());
    let server = service.serve(rmcp::transport::stdio()).await?;
    announcer.attach(server.peer().clone());
    server.waiting().await?;
    Ok(())
}

/// Every built-in agent's model catalogue, read from its spec for `tddy-tools list-models`:
/// the binary is the composition root that reads the registry and injects plain data into
/// the library. An agent whose spec declares a `models.list_command` lists through it
/// (rendered with the caller's resolved binary, or the binary name its tool file declares);
/// every other agent's catalogue is its spec's curated list.
fn agent_models_catalog(
    args: &tddy_tools::list_models::ListModelsArgs,
) -> anyhow::Result<Vec<tddy_tools::list_models::AgentModels>> {
    use tddy_coding_agent_specs::CodingAgentRegistry;
    use tddy_tools::list_models::{AgentModels, AgentModelsSource};

    // With `--tools-dir`, the host's registry: the built-ins with that directory's overrides
    // applied, refused when it does not load. Without it, the built-ins alone.
    let loaded;
    let registry = match &args.tools_dir {
        Some(dir) => {
            loaded = CodingAgentRegistry::load(&tddy_fs::DiskFs, dir)
                .map_err(|err| anyhow::anyhow!("--tools-dir {}: {err}", dir.display()))?;
            &loaded
        }
        None => CodingAgentRegistry::builtin_cached(),
    };
    Ok(registry
        .all()
        .into_iter()
        .map(|spec| {
            let names: Vec<String> = std::iter::once(spec.id.clone())
                .chain(registry.session_type_of(&spec.id).map(str::to_string))
                .collect();
            // The binary the listing runs: the caller's resolved one, else the name its
            // tool file declares (`binary.command`), searched on `PATH` by the OS.
            let binary = args.binary_path.clone().unwrap_or_else(|| {
                registry
                    .tools()
                    .get(&spec.id)
                    .map(|def| std::path::PathBuf::from(&def.binary.command))
                    .unwrap_or_default()
            });
            let source = match tddy_coding_agent_specs::model_listing_argv(spec, &binary) {
                Some(Ok((argv, adapter))) => AgentModelsSource::Listed { argv, adapter },
                _ => {
                    let (models, default_model) = spec.curated_models();
                    AgentModelsSource::Curated {
                        models,
                        default_model,
                    }
                }
            };
            AgentModels { names, source }
        })
        .collect())
}
