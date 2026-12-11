use crate::app_debug_evaluator::TauriNativeEvaluator;
use crate::complete_sign_in_when_the_browser_comes_back;

use crate::bounded_shutdown;
use crate::ipc;
use crate::native_notifications;
use crate::native_notifications::{
    DesktopContext, DesktopNotificationSubscriber, TauriDashboardWindow, TauriNotifier,
};
use crate::oauth_callback;
use crate::this_process_os_user;
use crate::DaemonShutdown;
use std::path::PathBuf;
use std::sync::Arc;
use tauri::Manager;
use tddy_daemon::runtime::{self, RuntimeOptions};
use tddy_metrics::listeners;
use tddy_rpc::MultiRpcService;
use tddy_tauri_rpc::MultiConnectionHost;

pub(crate) fn start_daemon(
    app: &tauri::App,
    config: tddy_daemon::config::DaemonConfig,
    config_path: PathBuf,
    spawn_client: Option<(tddy_spawn::spawn_worker::SpawnClient, i32)>,
    spawn_backend: tddy_spawn::supervisor_client::SpawnBackendChoice,
) -> anyhow::Result<()> {
    let handle = app.handle().clone();
    // Loopback only, on a port the OS assigns, served by this process: an address configured for a
    // *served* daemon (a LAN address out of `WEB_PUBLIC_URL`) is one a browser on this machine may
    // not reach, the callback carries an authorization code that must not go on the network, and a
    // fixed port is one another instance of this application may already hold. Bound here, before
    // the daemon is built, because the provider must be told the port. Failing to bind fails the
    // start: a window that cannot be signed in to is not a window to open.
    let callback_url = match config.github {
        Some(_) => {
            let listener = tauri::async_runtime::block_on(
                oauth_callback::CallbackListener::bind_os_assigned(),
            )?;
            let url = listener.callback_url();
            log::info!("[tddy-desktop] GitHub sign-in will come back to {url}");
            complete_sign_in_when_the_browser_comes_back(app, listener);
            Some(url)
        }
        None => None,
    };
    // The operator's native notifications: this process's own sessions, addressed on this daemon. Read
    // before `config` moves into the runtime, and an unresolvable user is a startup error rather than
    // notifications for everyone or for no one.
    native_notifications::register_tap_handler(&handle)?;
    let notifications = DesktopNotificationSubscriber::new(
        DesktopContext {
            os_user: this_process_os_user()?,
            daemon_instance_id: tddy_daemon_kernel::daemon_identity::local_instance_id_for_config(
                &config,
            ),
        },
        Arc::new(TauriNotifier::new(handle.clone())),
        Arc::new(TauriDashboardWindow::new(handle.clone())),
    );
    // `build` is assembly, `spawn` needs a runtime context, and so does the signal listener, so all
    // three run on Tauri's — the same runtime the two IPC commands are dispatched on, which is what
    // lets a response the daemon produces reach the sink a command registered.
    // The quit deadline is the hosted daemon's own stop config (`#hard-stop` 3/5) — read
    // before `config` moves into the runtime.
    let session_stop = config.session_stop.clone();
    let (state, shutdown) = tauri::async_runtime::block_on(async move {
        let daemon = runtime::build(
            config,
            RuntimeOptions::for_embedded(spawn_backend)
                .with_config_path(Some(config_path))
                // Reaches the auth services and stops there — never the configuration a settings
                // update writes back.
                .with_oauth_redirect(callback_url)
                .with_spawn_worker(spawn_client)
                .with_notification_subscriber(Arc::new(notifications))
                // `#app-debug` n5: the hosted daemon starts an approved script in this window
                // through the webview's own evaluation, which the page's CSP does not govern.
                .with_app_debug_native_evaluator(Arc::new(TauriNativeEvaluator::new(
                    handle.clone(),
                ))),
        )
        .await?;
        log::info!(
            "[tddy-desktop] daemon assembled with {} services",
            daemon.entries.len()
        );
        // TODO: the binary host sends "started"/"stopped" Telegram lifecycle messages from
        // `server::run_server`; this host does not, because window creation would then wait on a
        // Telegram HTTP call. Move the lifecycle message out of the HTTP server to share it.
        let children = daemon.children();
        // The roster behind every connection, whatever it is addressed to. `Arc` because the
        // resolver hands one out per connection and each connection's engine holds it.
        // Instrumented when the runtime built a registry, so the calls this in-process service
        // answers are counted under the `desktop` listener.
        let roster: Arc<dyn tddy_rpc::RpcService> = match daemon.metrics.clone() {
            Some(metrics) => Arc::new(tddy_rpc::InstrumentedRpcService::new(
                MultiRpcService::new(daemon.entries),
                metrics,
                listeners::DESKTOP,
            )),
            None => Arc::new(MultiRpcService::new(daemon.entries)),
        };
        let state = ipc::RpcState::new(MultiConnectionHost::new(ipc::DaemonRosters::over(roster)));
        let shutdown = DaemonShutdown {
            children,
            tasks: daemon.tasks.spawn(),
            session_stop,
        };
        #[cfg(unix)]
        exit_on_sigterm(&handle)?;
        Ok::<_, anyhow::Error>((state, shutdown))
    })?;

    app.manage(state);
    app.manage(shutdown);
    Ok(())
}

/// Ask the application to exit when a service manager (or a logout) sends `SIGTERM`, so the window
/// closes and [`stop_daemon`] runs.
///
/// Listening for the signal is also what takes it off its default disposition, so once this is
/// registered nothing else ends this process — which is exactly why registration failing is a
/// startup error rather than something to carry on without.
#[cfg(unix)]
fn exit_on_sigterm(app: &tauri::AppHandle) -> anyhow::Result<()> {
    let mut sigterm = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())?;
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        sigterm.recv().await;
        log::info!("[tddy-desktop] SIGTERM received — shutting the daemon down");
        app.exit(0);
    });
    Ok(())
}

/// Stop the daemon's children and abort its runtime tasks, the way the binary does on SIGTERM.
pub(crate) fn stop_daemon(app: &tauri::AppHandle) {
    let Some(shutdown) = app.try_state::<DaemonShutdown>() else {
        return;
    };
    let outcome = tauri::async_runtime::block_on(bounded_shutdown::shut_down_within(
        bounded_shutdown::quit_deadline(&shutdown.session_stop),
        shutdown.children.shut_down(),
    ));
    shutdown.tasks.abort_all();
    match outcome {
        bounded_shutdown::ShutdownOutcome::Finished => log::info!("[tddy-desktop] daemon stopped"),
        bounded_shutdown::ShutdownOutcome::GaveUpAfter(deadline) => log::warn!(
            "[tddy-desktop] daemon children did not stop within {deadline:?} — quitting anyway"
        ),
    }
}
