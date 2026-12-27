//! Web server and RPC wiring for tddy-daemon.

use std::path::PathBuf;
use std::sync::Arc;

use tddy_coder::web_server::{
    serve_web_bundle_on, serve_web_bundle_with_shutdown, ClientAllowedAgent, ClientConfig,
    ClientSandboxedCodebaseSupport,
};
use tddy_connectrpc::connect_router;
use tddy_daemon_auth::auth::GitHubAuthFlow;
use tddy_rpc::{MultiRpcService, RpcBridge};

use crate::config::DaemonConfig;
use tddy_daemon_kernel::daemon_identity::local_instance_id_for_config;
use tddy_telegram_control::telegram_notifier::{send_daemon_lifecycle_message, TelegramSender};

/// Everything [`run_server`] and [`run_server_on`] need to bring the daemon's HTTP surface up.
///
/// One struct rather than a positional list because the fields are wiring a caller assembles
/// piecemeal — every one of them reads as a name at the call site, and adding or removing a
/// service is a field, not a renumbering. Where the listener binds is not one of them: the
/// caller binds and hands the listener to [`run_server_on`], or names the address to
/// [`run_server`].
pub struct RunServerOptions {
    /// Directory holding the built `tddy-web` bundle, served as static files with an
    /// `index.html` fallback for client-side routes. Empty in relay mode, which serves no page.
    pub bundle_path: PathBuf,
    /// Services published over ConnectRPC at `/rpc/{service}/{method}`. No entries, no RPC route.
    pub rpc_entries: Vec<tddy_rpc::ServiceEntry>,
    /// LiveKit URL the served page connects to (`livekit.public_url`, else `livekit.url`).
    pub livekit_url: Option<String>,
    /// Shared presence room the served page joins (`livekit.common_room`).
    pub common_room: Option<String>,
    /// Whether this daemon joins the common room above (`livekit.enabled`). The page is told, so a
    /// daemon that stays out of it serves a page that does too.
    pub livekit_enabled: bool,
    /// This daemon's own instance id, so the page can tell which common-room daemon served it.
    pub daemon_instance_id: String,
    /// What this daemon's `--workspace-tools` jail confines, so the page it serves can offer the
    /// sandboxed-codebase placement on a daemon with no common room to advertise it in. `None` is
    /// a host that does not serve the placement at all, and the key is then left off `/api/config`.
    /// Built by [`serving_sandboxed_codebase_support`], never restated from a platform string.
    pub sandboxed_codebase: Option<ClientSandboxedCodebaseSupport>,
    /// The GitHub sign-in flow this daemon's `auth.AuthService` serves, from
    /// [`tddy_daemon_auth::auth::github_auth_flow`] — the function `GetClientConfig` reads too.
    /// `None` is a daemon with no auth service, and the key is then left off `/api/config`.
    pub auth_flow: Option<GitHubAuthFlow>,
    /// Startup snapshot of the agent allowlist, for the UI before `ListAgents` hydrates it.
    pub allowed_agents: Vec<ClientAllowedAgent>,
    /// Browser `DEBUG` mask served at `/api/config` (daemon `debug`). `None` = off.
    pub debug: Option<String>,
    /// Config and sender for the "started"/"stopped" Telegram lifecycle messages. `None` sends none.
    pub lifecycle_telegram: Option<(DaemonConfig, Arc<dyn TelegramSender + Send + Sync>)>,
    /// The daemon's Prometheus metrics. `Some` records every RPC the web listener serves
    /// (through [`tddy_rpc::InstrumentedRpcService`]); `None` serves RPCs uninstrumented.
    /// The `/metrics` listener itself is the binary's to start (see `main.rs`) — this is only
    /// the recording half, so an embedding host that serves no HTTP still counts its RPCs.
    pub metrics: Option<Arc<tddy_metrics::DaemonMetrics>>,
    /// Lets an external task (e.g. an idle-timeout monitor) trigger graceful shutdown without
    /// ctrl_c or SIGTERM. When `None`, only OS signals shut the server down.
    pub shutdown_rx: Option<tokio::sync::oneshot::Receiver<()>>,
}

/// This daemon's jail capability in the shape `/api/config` serves it.
///
/// One translation of [`tddy_daemon_livekit::livekit_peer_discovery::sandboxed_codebase_support`]
/// into the web server's vocabulary, so the serving payload and the common-room advertisement
/// answer the same question from the same place. A second `cfg!(target_os = ...)` here would be a
/// second answer, and `confines_filesystem` is the boolean the UI turns into a confinement promise.
pub fn serving_sandboxed_codebase_support() -> Option<ClientSandboxedCodebaseSupport> {
    tddy_daemon_livekit::livekit_peer_discovery::sandboxed_codebase_support().map(|support| {
        ClientSandboxedCodebaseSupport {
            confines_filesystem: support.confines_filesystem,
        }
    })
}

/// The RPC service the web listener serves: the roster, instrumented with `metrics` when the
/// daemon has a `metrics:` section, bare otherwise. Split out so the metrics acceptance suite
/// can drive the exact service the listener serves without booting HTTP.
pub fn rpc_service_for(
    entries: Vec<tddy_rpc::ServiceEntry>,
    metrics: Option<Arc<tddy_metrics::DaemonMetrics>>,
) -> Arc<dyn tddy_rpc::RpcService> {
    let multi = MultiRpcService::new(entries);
    match metrics {
        Some(metrics) => {
            let recorder: Arc<dyn tddy_rpc::RpcCallRecorder> = metrics;
            Arc::new(tddy_rpc::InstrumentedRpcService::new(
                multi,
                recorder,
                tddy_metrics::listeners::WEB,
            ))
        }
        None => Arc::new(multi),
    }
}

/// Start the web server with static bundle and RPC services, binding `host:port` first.
///
/// The Telegram "started" message goes out before the bind, so a daemon that cannot reach
/// Telegram fails startup rather than running unannounced; a bind failure surfaces as the error
/// [`serve_web_bundle_with_shutdown`] names.
pub async fn run_server(
    host: impl AsRef<str>,
    port: u16,
    options: RunServerOptions,
) -> anyhow::Result<()> {
    serve(
        options,
        ToBind {
            host: host.as_ref().to_string(),
            port,
        },
    )
    .await
}

/// Start the web server on a listener the caller already bound.
///
/// The caller binds — with port 0 when it does not care which port it gets — and keeps the
/// listener, so the port is never released between the bind and the server taking it. Use
/// [`run_server`] when the server itself should bind.
pub async fn run_server_on(
    listener: tokio::net::TcpListener,
    options: RunServerOptions,
) -> anyhow::Result<()> {
    serve(options, ListenerAlreadyBound(listener)).await
}

/// What [`serve`] starts the HTTP server on: a listener the caller bound, or an address to bind.
enum ToBindOrAlreadyBound {
    ListenerAlreadyBound(tokio::net::TcpListener),
    ToBind { host: String, port: u16 },
}

use ToBindOrAlreadyBound::{ListenerAlreadyBound, ToBind};

/// Everything [`run_server`] and [`run_server_on`] do besides taking the listener: the Telegram
/// "started" message, the RPC router, the client configuration and the shutdown wiring — shared,
/// because the two entry points differ only in who holds the bind.
async fn serve(options: RunServerOptions, on: ToBindOrAlreadyBound) -> anyhow::Result<()> {
    let RunServerOptions {
        bundle_path,
        rpc_entries,
        livekit_url,
        common_room,
        livekit_enabled,
        daemon_instance_id,
        sandboxed_codebase,
        auth_flow,
        allowed_agents,
        debug,
        lifecycle_telegram,
        metrics,
        shutdown_rx,
    } = options;

    if let Some((ref cfg, ref sender)) = lifecycle_telegram {
        let instance_id = local_instance_id_for_config(cfg);
        let msg = format!("tddy-daemon started ({})", instance_id);
        send_daemon_lifecycle_message(cfg, sender.as_ref(), &msg).await?;
    }

    let rpc_router = if rpc_entries.is_empty() {
        None
    } else {
        Some(connect_router(RpcBridge::new(rpc_service_for(
            rpc_entries,
            metrics,
        ))))
    };

    let client_config = ClientConfig {
        livekit_url,
        livekit_room: None,
        common_room,
        daemon_mode: Some(true),
        allowed_agents,
        debug,
        daemon_instance_id: Some(daemon_instance_id),
        livekit_enabled: Some(livekit_enabled),
        sandboxed_codebase,
        auth_flow: auth_flow.map(|flow| flow.as_str().to_string()),
    };

    let shutdown_copy = lifecycle_telegram.clone();
    let shutdown = async move {
        // Either an OS signal or an external channel fires the shutdown.
        if let Some(rx) = shutdown_rx {
            tokio::select! {
                _ = shutdown_signal() => {}
                _ = async { let _ = rx.await; } => {}
            }
        } else {
            shutdown_signal().await;
        }
        if let Some((cfg, sender)) = shutdown_copy {
            let _ =
                send_daemon_lifecycle_message(&cfg, sender.as_ref(), "tddy-daemon stopped").await;
        }
    };

    match on {
        ListenerAlreadyBound(listener) => {
            serve_web_bundle_on(
                listener,
                bundle_path,
                rpc_router,
                Some(client_config),
                shutdown,
            )
            .await
        }
        ToBind { host, port } => {
            serve_web_bundle_with_shutdown(
                host,
                port,
                bundle_path,
                rpc_router,
                Some(client_config),
                shutdown,
            )
            .await
        }
    }
}

async fn shutdown_signal() {
    let ctrl_c = async {
        let _ = tokio::signal::ctrl_c().await;
    };

    #[cfg(unix)]
    let terminate = async {
        match tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
            Ok(mut s) => {
                s.recv().await;
            }
            Err(_) => std::future::pending::<()>().await,
        }
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = ctrl_c => {},
        _ = terminate => {},
    }
}
