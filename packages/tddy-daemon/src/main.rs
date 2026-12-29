//! tddy-daemon — multi-user daemon for tddy-* tools.
//!
//! Runs as root process. Handles GitHub auth, user mapping, session discovery,
//! and spawns tddy-* processes as the target OS user.
//!
//! The bootstrap itself lives in [`tddy_daemon::runtime`]: this binary is one of its hosts, and a
//! process that embeds the daemon is another. What is left here is what only a binary owns — the
//! argument parsing, the pre-tokio fork of the spawn worker, the HTTP listener, and the signals a
//! service manager sends it.

use std::path::PathBuf;

use clap::Parser;
use tddy_daemon::runtime::{self, RuntimeOptions};

#[derive(Parser, Debug)]
#[command(name = "tddy-daemon")]
#[command(about = "Multi-user daemon for tddy-* tools")]
struct Args {
    /// Path to config file (YAML)
    #[arg(short, long, env = "TDDY_DAEMON_CONFIG")]
    config: Option<PathBuf>,

    /// Run in relay mode: no web bundle required, idle-timeout auto-shutdown,
    /// forwards RPCs to a remote peer via LiveKit.
    #[arg(long)]
    relay: bool,
}

fn main() -> anyhow::Result<()> {
    // Ignore SIGPIPE — writing to spawn worker pipe after it dies would otherwise crash the daemon
    #[cfg(unix)]
    unsafe {
        libc::signal(libc::SIGPIPE, libc::SIG_IGN);
    }

    // Decided once, here, from how this process was started — before the logger or tokio start
    // any thread, and never re-read from config. A process `tddy-supervisor` started spawns through
    // it; any other forks a worker below. The socket variable is removed from this process's
    // environment now, while it is single-threaded, so no child the daemon spawns itself inherits it.
    let spawn_backend =
        tddy_spawn::supervisor_client::SpawnBackendChoice::adopt_from_environment(|key| {
            std::env::var_os(key)
        })
        .consume_from_process_environment();

    let args = Args::parse();
    let config_path = args
        .config
        .as_deref()
        .ok_or_else(|| anyhow::anyhow!("--config is required"))?;

    // Which users.yaml this deployment reads is the environment's to say (the supervisor names
    // its hand-over at exec); the config library reads none of it, so the source is resolved
    // here and handed in.
    let users_file_source = tddy_daemon_kernel::users_file::from_environment(config_path);
    let config = tddy_daemon::config::DaemonConfig::load_with_users_on(
        &tddy_fs::DiskFs,
        config_path,
        &users_file_source,
    )?;

    let log_config = config
        .log
        .clone()
        .unwrap_or_else(|| tddy_core::default_log_config(None, None));
    tddy_core::init_tddy_logger(std::sync::Arc::new(tddy_fs::DiskFs), log_config);

    log::info!("tddy-daemon loaded config from {}", config_path.display());

    // Fork spawn worker before tokio — fork() from multi-threaded process can deadlock. Skipped
    // entirely on a supervised host: there, `tddy-supervisor` spawns sessions, and a worker the
    // daemon could reach for would be a way to spawn one with less isolation than it asked for.
    let spawn_client = tddy_spawn::supervisor_client::spawn_worker_for(
        tddy_git_exec::resolved_git_program()?,
        &spawn_backend,
        std::sync::Arc::new(tddy_fs::DiskFs),
    )?;
    #[cfg(unix)]
    if let Some((_, worker_pid)) = spawn_client.as_ref() {
        log::info!(
            "spawn worker pid={} (strace while debugging spawns: sudo strace -f -tt -T -p {})",
            worker_pid,
            worker_pid
        );
    }

    // Scope git's ssh command to this daemon — applied to remote fetches only, without polluting the
    // process environment or global git config. See DaemonConfig::git / GitConfig::ssh_command.
    tddy_core::set_git_ssh_command(config.git.as_ref().and_then(|g| g.ssh_command.clone()));
    tddy_core::set_git_network_timeout(config.git_network_timeout());

    // Validated before anything is assembled, so a missing port or web bundle fails at startup
    // rather than after the roster is built. Neither field is environment-overridable, so what the
    // runtime resolves them to is what is checked here.
    let (port, bundle_path_opt) = tddy_daemon::startup::startup_config_check(&config, args.relay)?;
    // The private /metrics listener must never sit on the public web port: refuse the config
    // naming both settings rather than serving operator internals on the public listener.
    if let Err(refusal) =
        tddy_daemon::config::check_metrics_listen(&config.listen, config.metrics.as_ref())
    {
        anyhow::bail!("invalid metrics section: {refusal}");
    }
    // In relay mode bundle_path is None; in non-relay mode startup_config_check already
    // guaranteed it is Some (returning Err otherwise). Unwrap is safe for non-relay path.
    let bundle_path = bundle_path_opt.unwrap_or_else(|| PathBuf::from(""));

    // In relay mode, the daemon shuts itself down after this much idleness.
    let relay_idle_timeout: Option<std::time::Duration> = if args.relay {
        config
            .relay
            .as_ref()
            .map(|r| std::time::Duration::from_secs(r.idle_timeout_secs))
    } else {
        None
    };

    let rt = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?;
    rt.block_on(async move {
        let daemon = runtime::build(
            config,
            RuntimeOptions::for_binary(spawn_backend)
                .with_config_path(Some(config_path.to_path_buf()))
                .with_relay_idle_timeout(relay_idle_timeout)
                .with_spawn_worker(spawn_client),
        )
        .await?;

        let host = daemon
            .config
            .listen
            .web_host
            .clone()
            .unwrap_or_else(|| "0.0.0.0".to_string());
        log::info!("tddy-daemon listening on {}:{}", host, port);

        let livekit_url = daemon
            .config
            .livekit
            .as_ref()
            .and_then(|l| l.public_url.clone())
            .or_else(|| daemon.config.livekit.as_ref().and_then(|l| l.url.clone()));
        let common_room = daemon
            .config
            .livekit
            .as_ref()
            .and_then(|l| l.common_room.clone());
        // The operator's switch, so a page served by a daemon that joins no common room joins none
        // either — the url and room above name a room it *could* join, not one it does.
        let livekit_enabled =
            tddy_daemon::config::LiveKitConfig::common_room_enabled(daemon.config.livekit.as_ref());
        // Browser DEBUG mask (debug-package namespaces) exposed at /api/config; see DaemonConfig::debug.
        let web_debug = daemon.config.debug.clone();
        // The startup snapshot the web bundle is served with. Config entries only: assistants are
        // created and deleted while the daemon runs, so no snapshot could stay right about them —
        // `ListAgents` is their live source, and it reads the registry on every call.
        let allowed_agents: Vec<tddy_coder::web_server::ClientAllowedAgent> =
            tddy_daemon_kernel_api::api::agent_list_mapping::agent_allowlist_rows(
                &daemon.config,
                &[],
            )
            .into_iter()
            .map(|row| tddy_coder::web_server::ClientAllowedAgent {
                id: row.id,
                label: row.display_label,
            })
            .collect();
        let daemon_instance_id =
            tddy_daemon_kernel::daemon_identity::local_instance_id_for_config(&daemon.config);

        // The children this daemon will have to reap, captured before `tasks` moves out of the
        // runtime below.
        let children = daemon.children();

        // The private Prometheus listener, on its own port: absent without `metrics:`. Bound
        // before the web listener so a held metrics port fails startup instead of a half-running
        // daemon, and stopped with it below — dropping the sender resolves the serve future.
        let (metrics_stop_tx, metrics_stop_rx) = tokio::sync::oneshot::channel::<()>();
        let metrics_task = match (daemon.config.metrics.as_ref(), daemon.metrics.clone()) {
            (Some(metrics_config), Some(metrics)) => {
                let server =
                    tddy_metrics::MetricsServer::bind(metrics_config.listen, metrics).await?;
                log::info!("tddy-daemon serving /metrics on {}", metrics_config.listen);
                Some(tokio::spawn(server.serve(async move {
                    let _ = metrics_stop_rx.await;
                })))
            }
            _ => None,
        };

        // Start what the runtime assembled but left to its host: the local socket, the common-room
        // participant, peer discovery, the Telegram dispatcher and the background loops.
        let tasks = daemon.tasks.spawn();

        // Spawn a task that reaps this daemon's children as soon as it receives SIGTERM,
        // independent of how long the HTTP server takes to drain open connections. This prevents
        // orphaned Claude processes, orphaned workspace jails and an orphaned index daemon when
        // systemd escalates to SIGKILL
        // (`docs/dev/todo/2026-09-15-the-daemon-orphans-its-sandbox-children-on-shutdown.md`).
        let children_on_signal = children.clone();
        let _kill_on_signal_task = tokio::spawn(async move {
            #[cfg(unix)]
            {
                if let Ok(mut sig) =
                    tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
                {
                    sig.recv().await;
                    log::info!(
                        target: "tddy_daemon",
                        "SIGTERM received — stopping every child this daemon spawned"
                    );
                    children_on_signal.shut_down().await;
                }
            }
        });

        let res = tddy_daemon::server::run_server(
            host,
            port,
            tddy_daemon::server::RunServerOptions {
                bundle_path,
                rpc_entries: daemon.entries,
                livekit_url,
                common_room,
                livekit_enabled,
                daemon_instance_id,
                // The same capability the common-room advertisement publishes, read from the same
                // function — so a daemon with no common room still tells the page it serves whether it
                // can hold a jailed checkout, and what that jail confines.
                sandboxed_codebase: tddy_daemon::server::serving_sandboxed_codebase_support(),
                // The flow of the auth service `daemon.entries` registered, decided by the same function
                // that registered it — and the one `GetClientConfig` answers from.
                auth_flow: tddy_daemon_auth::auth::github_auth_flow(&daemon.config),
                allowed_agents,
                debug: web_debug,
                lifecycle_telegram: daemon.lifecycle_telegram,
                // The serving path wraps the roster in the instrumented service, so every web RPC
                // is counted on the same registry the private listener scrapes.
                metrics: daemon.metrics.clone(),
                shutdown_rx: daemon.relay_shutdown, // Some(rx) in relay mode; None otherwise
            },
        )
        .await;

        // Stop the private listener with the web one: the sender's drop resolves the serve
        // future, and the task is awaited so a scrape in flight finishes before exit.
        drop(metrics_stop_tx);
        if let Some(task) = metrics_task {
            let _ = task.await;
        }

        // The same reap after the server finishes: a graceful ctrl-c never delivered the SIGTERM
        // above, and a session — or a jail — started while the first pass ran would otherwise be
        // left behind. Before `abort_all`, because the reaper it aborts is not what stops these.
        // The freeze watchdog stops before the reap: a tick racing it would capture agents the
        // shutdown is already terminating.
        tasks.abort_freeze_watchdog();
        children.shut_down().await;

        tasks.abort_all();
        res
    })
}
