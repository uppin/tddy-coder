//! Tddy Desktop: `tddy-daemon` and its dashboard in a single process.
//!
//! This is the daemon's second host. `tddy-daemon`'s `main` assembles the roster with
//! [`tddy_daemon::runtime::build`] and serves it over HTTP; this application assembles the same
//! roster and serves it over the webview's IPC bridge instead. Nothing listens on a TCP port —
//! that is the point: the dashboard reaches the daemon over a channel no other local process can
//! address.
//!
//! The startup order is load-bearing. The spawn worker is forked before any async runtime exists,
//! because `fork` from a multi-threaded process can deadlock, and Tauri's runtime is
//! multi-threaded from the moment it is touched.

pub mod app_debug_evaluator;
mod bounded_shutdown;
pub mod build_staging;
mod config_source;
mod daemon_host;
mod dev_url;
mod file_drop;
mod invocation;
mod ipc;
pub mod native_notifications;
mod oauth_callback;
pub mod quit_flow;

use crate::daemon_host::request_quit;
use crate::daemon_host::start_daemon;
use crate::daemon_host::stop_daemon;
use crate::daemon_host::tddy_force_quit;
use crate::quit_flow::QuitFlow;
use std::sync::Mutex;
use tauri::webview::{PageLoadEvent, PageLoadPayload};
use tauri::{
    DragDropEvent, Emitter, EventTarget, Manager, RunEvent, Url, Webview, WebviewUrl,
    WebviewWindowBuilder, Window, WindowEvent,
};
use tddy_daemon::runtime::{DaemonChildren, RuntimeTaskHandles};
use tokio::sync::Notify;

/// The window the dashboard is loaded into.
pub(crate) const MAIN_WINDOW_LABEL: &str = "main";

/// Which build this binary is: the whole marker is compiled in by the build (`TDDY_DESKTOP_MODE_MARKER`
/// in the production target's `rustc_env`, BUILD.bazel), `tddy-desktop-mode=development` everywhere
/// else. Logged at startup, so `strings` on a built binary tells the two apart — the check
/// `scripts/bundle-desktop.sh` makes before wrapping one: a development binary bundled and installed
/// would open a blank window, because it loads a Vite server that is not there.
const MODE_MARKER: &str = match option_env!("TDDY_DESKTOP_MODE_MARKER") {
    Some(marker) => marker,
    None => "tddy-desktop-mode=development",
};

/// What the application has to stop when it exits: the daemon's own children, and the tasks its
/// runtime started. The `tddy-daemon` binary does exactly this on `SIGTERM` — a claude-cli session
/// outlives the RPC surface otherwise, and an orphaned one survives the app that started it; a
/// workspace jail and the index daemon likewise; and the agent-tool socket this instance bound
/// would be left as a file nobody listens on.
struct DaemonShutdown {
    children: DaemonChildren,
    tasks: RuntimeTaskHandles,
    /// The session host, when this daemon serves sessions: the quit flow starts its shutdown
    /// terminations from here (`#hard-stop` 5/5). `None` serves nothing to wait for.
    session_host:
        Option<std::sync::Arc<tddy_session_lifecycle::connection_service::DaemonSessionHost>>,
    /// The hosted daemon's stop config: the quit deadline is its grace plus its capture budget
    /// plus slack (`#hard-stop` 3/5).
    session_stop: tddy_daemon_kernel::config::SessionStopConfig,
    /// The quit's decision state: the first `ExitRequested` holds the exit and begins the
    /// shutdown, a second one forces it (`#hard-stop` 5/5).
    flow: Mutex<QuitFlow>,
    /// What the dialog's Force quit — and a second quit request — notifies.
    force: std::sync::Arc<Notify>,
}

/// Start the application: assemble the daemon, host it for the webview, and open the dashboard.
pub fn run() -> anyhow::Result<()> {
    // Before anything else: a command line asking for help must not open a second instance.
    match invocation::from_args(std::env::args_os().skip(1)).map_err(anyhow::Error::msg)? {
        invocation::Invocation::Run => {}
        invocation::Invocation::Help => {
            print!("{}", invocation::help());
            return Ok(());
        }
        invocation::Invocation::Version => {
            println!("{}", invocation::version());
            return Ok(());
        }
    }

    // Ignore SIGPIPE — writing to the spawn worker pipe after it dies would otherwise kill the app.
    #[cfg(unix)]
    unsafe {
        libc::signal(libc::SIGPIPE, libc::SIG_IGN);
    }

    // Decided before anything starts a thread, from how this process was started; the socket
    // variable is removed from this process's environment here, while that is still sound, so no
    // child the hosted daemon spawns itself inherits it.
    let spawn_backend =
        tddy_spawn::supervisor_client::SpawnBackendChoice::adopt_from_environment(|key| {
            std::env::var_os(key)
        })
        .consume_from_process_environment();

    let source = config_source::resolve()?;
    let config = source.load_config()?;

    let log_config = config
        .log
        .clone()
        .unwrap_or_else(|| tddy_core::default_log_config(None, None));
    tddy_core::init_tddy_logger(std::sync::Arc::new(tddy_fs::DiskFs), log_config);
    log::info!(
        "[tddy-desktop] hosting tddy-daemon from {} (workspace {}, {})",
        source.config_path.display(),
        source.workspace_root.display(),
        MODE_MARKER
    );

    // Fork the spawn worker before anything starts a runtime: `fork` from a multi-threaded process
    // can deadlock, and every line below this one may touch Tauri's. Skipped on a supervised host,
    // where `tddy-supervisor` spawns sessions instead.
    let spawn_client = tddy_spawn::supervisor_client::spawn_worker_for(
        tddy_git_exec::resolved_git_program()?,
        &spawn_backend,
        std::sync::Arc::new(tddy_fs::DiskFs),
    )?;
    #[cfg(unix)]
    if let Some((_, worker_pid)) = spawn_client.as_ref() {
        log::info!("[tddy-desktop] spawn worker pid={worker_pid}");
    }

    // Scope git's ssh command to this daemon, without polluting the process environment or the
    // global git config. See DaemonConfig::git / GitConfig::ssh_command.
    tddy_core::set_git_ssh_command(config.git.as_ref().and_then(|g| g.ssh_command.clone()));
    tddy_core::set_git_network_timeout(config.git_network_timeout());

    // The Tauri context is created before the app so a development run can point it at the Vite
    // server of its own checkout (TDDY_DESKTOP_DEV_URL, `./desktop-dev`), which
    // `dashboard_url` below then reads. A production binary compiles with `custom-protocol` on, so
    // `is_dev()` is false there and the variable is ignored entirely — an installed app always
    // loads its embedded dashboard.
    let mut context = tauri::generate_context!();
    if tauri::is_dev() {
        let raw_dev_url = std::env::var(dev_url::DEV_URL_ENV_VAR).ok();
        if let Some(url) = dev_url::dev_server_url(raw_dev_url.as_deref())? {
            context.config_mut().build.dev_url = Some(url);
        }
    } else {
        // Tauri's window and asset resolution key off its own `cfg(dev)`, which its build
        // script derives from the build-script run — under Bazel that run is shared with the
        // development crate, so a production binary can still carry it. The dev URL is the
        // one thing that state acts on, so a production context names none: the window then
        // loads the embedded dashboard and the assets resolve from it.
        context.config_mut().build.dev_url = None;
    }

    let dashboard = dashboard_url(context.config());
    let config_path = source.config_path;
    let builder = tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_notification::init());

    // Only in a `--features wdio` build, which is the e2e suite's. The plugin serves WebDriver
    // from inside this process — a listening socket that can drive the UI and invoke commands —
    // so it must never reach a shipped bundle. Compiled out entirely rather than disabled at
    // runtime: there is no configuration of a release build that can turn it on.
    #[cfg(feature = "wdio")]
    let builder = builder.plugin(tauri_plugin_wdio_webdriver::init());

    let app = builder
        .invoke_handler(tauri::generate_handler![
            ipc::tddy_rpc_connect,
            ipc::tddy_rpc_send,
            ipc::tddy_rpc_disconnect,
            file_drop::tddy_dropped_files_describe,
            file_drop::tddy_dropped_file_read,
            tddy_force_quit
        ])
        .manage(file_drop::DroppedFiles::default())
        .on_window_event(relay_drags_to_the_page)
        .on_page_load(reap_the_departing_pages_connections)
        .setup(move |app| {
            start_daemon(app, config, config_path, spawn_client, spawn_backend)?;
            open_dashboard_window(app, dashboard)?;
            Ok(())
        })
        .build(context)?;

    app.run(|app, event| {
        match event {
            // A user or OS quit request holds the exit and runs the shutdown off the UI thread
            // (`#hard-stop` 5/5); the exit the flow itself asks for carries a code and is let
            // through, and only then does the run loop reach `Exit`.
            RunEvent::ExitRequested {
                code: None, api, ..
            } => {
                api.prevent_exit();
                request_quit(app);
            }
            RunEvent::ExitRequested { .. } => {}
            RunEvent::Exit => {
                stop_daemon(app);
            }
            _ => {}
        }
    });
    Ok(())
}

/// Tell the page about a drag over the window — and make a drop's files, and only that drop's,
/// readable by it.
///
/// The window keeps Tauri's native drag-drop handler, which is what knows the real paths; while it
/// does, the page never sees an HTML5 drag. Tauri's own `tauri://drag-*` events do reach the page,
/// but with positions in whatever unit the platform's webview measured (see
/// [`file_drop::drag_step_of`]), so the page listens to the step re-emitted here instead. The drop
/// is recorded before it is emitted, so by the time the page can ask to read a dropped file the
/// file is readable.
fn relay_drags_to_the_page(window: &Window, event: &WindowEvent) {
    let WindowEvent::DragDrop(drag) = event else {
        return;
    };
    if window.label() != MAIN_WINDOW_LABEL {
        return;
    }
    if let DragDropEvent::Drop { paths, .. } = drag {
        log::debug!(
            "[tddy-desktop] {} path(s) dropped on the window",
            paths.len()
        );
        window.state::<file_drop::DroppedFiles>().record_drop(paths);
    }
    let scale_factor = match window.scale_factor() {
        Ok(scale_factor) => scale_factor,
        Err(error) => {
            log::warn!("[tddy-desktop] a drag step was not relayed: no scale factor: {error}");
            return;
        }
    };
    let Some(step) = file_drop::drag_step_of(drag, scale_factor) else {
        return;
    };
    if let Err(error) = window.emit_to(
        EventTarget::labeled(MAIN_WINDOW_LABEL),
        file_drop::NATIVE_DRAG_EVENT,
        step,
    ) {
        log::warn!("[tddy-desktop] a drag step was not relayed to the page: {error}");
    }
}

/// Release every connection the page that is being replaced had open.
///
/// A page owns its connections: it mints an epoch per transport and holds the daemon connection
/// plus one per attached session. When that page goes — a reload, or the navigation a completed
/// sign-in performs — it takes the memory of those epochs with it, so it can no longer release
/// them and nothing else knows they exist. Left alone they linger: the host only notices a departed
/// page lazily, when a response it can no longer deliver is published, which for an idle connection
/// is never. One slot used to make this automatic, because `connect` overwrote it; a map of
/// connections has to be told.
///
/// **Ordering is the whole difficulty**, because this fires on the *arriving* page's load, not the
/// departing one's: reaping late would take out the connections the new page has just opened.
/// [`PageLoadEvent::Started`] is the commit of the new document — before its scripts are injected
/// and therefore before it can invoke anything — and the reap is awaited here rather than spawned,
/// so it has finished by the time this returns and the new page begins to run. `block_on` drives
/// the reap to completion on this very thread — blocking here is the point, since a spawned reap
/// could still be running once the arriving page starts opening connections of its own.
fn reap_the_departing_pages_connections(webview: &Webview, page: &PageLoadPayload<'_>) {
    // `Finished` is the arriving page already running — by then it has opened its own connections,
    // and reaping would take them with it.
    if !matches!(page.event(), PageLoadEvent::Started) {
        return;
    }
    // Connections are not attributed to a webview by the host, and only the dashboard opens any, so
    // the reap is scoped to the one window that owns them rather than to whatever loaded a page.
    if webview.label() != MAIN_WINDOW_LABEL {
        return;
    }
    // Before the daemon is assembled there is no host and nothing to reap — the dashboard's very
    // first load reaches here, and it precedes every connection there has ever been.
    let Some(state) = webview.try_state::<ipc::RpcState>() else {
        return;
    };
    log::debug!("[tddy-desktop] a new page committed; releasing what the previous one held");
    tauri::async_runtime::block_on(state.disconnect_all());
}

/// Assemble the daemon, hand its roster to the webview host, and start what the runtime left to
/// its host to start.
/// Wait for a GitHub sign-in to come back, and send the dashboard to its own callback route.
///
/// The daemon's answer to this is its web server, which this application does not run. What is
/// opened here serves one path and closes as soon as a sign-in completes.
///
/// The dashboard's existing `/auth/callback` route performs the exchange, so no part of the sign-in
/// is re-implemented: the code is carried from the browser back into the window, and the same code
/// path a browser tab uses takes it from there.
fn complete_sign_in_when_the_browser_comes_back(
    app: &tauri::App,
    listener: oauth_callback::CallbackListener,
) {
    let handle = app.handle().clone();
    tauri::async_runtime::spawn(async move {
        let params = match listener.wait().await {
            Ok(params) => params,
            Err(error) => {
                log::error!("[tddy-desktop] the sign-in callback could not be served: {error}");
                return;
            }
        };
        let Some(window) = handle.get_webview_window(MAIN_WINDOW_LABEL) else {
            log::error!("[tddy-desktop] a sign-in came back with no window to complete it in");
            return;
        };
        match callback_route(&params, handle.config()) {
            Ok(route) => match window.navigate(route) {
                Ok(()) => {
                    log::info!("[tddy-desktop] sign-in came back; completing it in the window")
                }
                Err(error) => {
                    log::error!("[tddy-desktop] could not open the callback route: {error}")
                }
            },
            Err(error) => log::error!("[tddy-desktop] the callback route is not a url: {error}"),
        }
    });
}

/// The dashboard's own callback route, carrying what the browser brought back.
fn callback_route(
    params: &oauth_callback::CallbackParams,
    config: &tauri::Config,
) -> anyhow::Result<Url> {
    let base = match dashboard_url(config) {
        WebviewUrl::External(url) => url.to_string(),
        _ => "tauri://localhost/".to_string(),
    };
    let mut route = Url::parse(base.trim_end_matches('/'))?.join("/auth/callback")?;
    route
        .query_pairs_mut()
        .append_pair("code", &params.code)
        .append_pair("state", &params.state);
    Ok(route)
}

/// The OS user this process runs as: the operator whose sessions this desktop shows notifications for.
#[cfg(unix)]
fn this_process_os_user() -> anyhow::Result<String> {
    // SAFETY: `getuid` has no preconditions and cannot fail.
    let uid = unsafe { libc::getuid() };
    tddy_session_lifecycle::user_sessions_path::username_for_uid(uid).ok_or_else(|| {
        anyhow::anyhow!(
            "cannot resolve the OS user this desktop runs as, which its native notifications are for"
        )
    })
}

/// Tddy Desktop is unix-only (the daemon's local socket is), so no other platform reaches a user to
/// resolve.
#[cfg(not(unix))]
fn this_process_os_user() -> anyhow::Result<String> {
    anyhow::bail!("Tddy Desktop's native notifications need a unix OS user")
}

/// Where the dashboard is loaded from.
///
/// A development build loads the Vite server its `build.devUrl` names: the default in
/// `tauri.conf.json`, or the one `TDDY_DESKTOP_DEV_URL` put into the context above. A production
/// build embeds the dashboard and serves it over Tauri's asset protocol. No HTTP listener either way.
fn dashboard_url(config: &tauri::Config) -> WebviewUrl {
    if tauri::is_dev() {
        if let Some(url) = config.build.dev_url.clone() {
            return WebviewUrl::External(url);
        }
    }
    WebviewUrl::App("index.html".into())
}

/// Open the dashboard window, sending links that leave it to the operator's browser.
fn open_dashboard_window(app: &tauri::App, dashboard: WebviewUrl) -> anyhow::Result<()> {
    let page_origin = match &dashboard {
        WebviewUrl::External(url) => Some(url.clone()),
        _ => None,
    };
    let handle = app.handle().clone();
    WebviewWindowBuilder::new(app, MAIN_WINDOW_LABEL, dashboard)
        .title("Tddy Desktop")
        .inner_size(1280.0, 800.0)
        .position(120.0, 80.0)
        .on_navigation(move |url| {
            if !leaves_the_dashboard(url, page_origin.as_ref()) {
                return true;
            }
            open_in_system_browser(&handle, url.as_str());
            false
        })
        .build()?;
    Ok(())
}

/// Whether `url` is somewhere other than the dashboard — a documentation link, a GitHub PR, an
/// OAuth consent screen — and therefore belongs in the operator's browser rather than in a window
/// whose only job is the dashboard.
fn leaves_the_dashboard(url: &Url, page_origin: Option<&Url>) -> bool {
    if !matches!(url.scheme(), "http" | "https") {
        return false;
    }
    // The asset protocol reaches the bundle as `http://tauri.localhost` on some platforms and
    // `tauri://localhost` on others; both are this application's own page.
    if matches!(url.host_str(), Some("tauri.localhost") | Some("localhost"))
        && page_origin.is_none()
    {
        return false;
    }
    match page_origin {
        Some(origin) => url.origin() != origin.origin(),
        None => true,
    }
}

/// Hand `url` to the operator's browser, reporting a refusal rather than swallowing it — a link
/// that silently does nothing is indistinguishable from a broken dashboard.
fn open_in_system_browser(app: &tauri::AppHandle, url: &str) {
    use tauri_plugin_opener::OpenerExt;

    if let Err(error) = app.opener().open_url(url, None::<&str>) {
        log::warn!("[tddy-desktop] could not open {url} in the system browser: {error}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rstest::rstest;

    const THE_DEV_SERVER: &str = "http://localhost:5173";

    fn url(value: &str) -> Url {
        Url::parse(value).expect("a test url")
    }

    #[rstest]
    #[case::a_page_of_the_dev_server("http://localhost:5173/sessions/7", Some(THE_DEV_SERVER))]
    #[case::the_bundle_over_the_asset_protocol("http://tauri.localhost/index.html", None)]
    #[case::the_bundle_over_the_custom_scheme("tauri://localhost/index.html", None)]
    fn keeps_the_dashboards_own_pages_in_the_window(
        #[case] target: &str,
        #[case] dev_server: Option<&str>,
    ) {
        // Given a page the dashboard itself serves
        let dev_server = dev_server.map(url);

        // When the webview is asked to navigate to it
        let leaves = leaves_the_dashboard(&url(target), dev_server.as_ref());

        // Then it stays in the window
        assert!(!leaves, "{target} was sent out of the window");
    }

    #[rstest]
    #[case::in_dev("https://github.com/tddy/tddy-coder/pull/1", Some(THE_DEV_SERVER))]
    #[case::in_a_bundle("https://github.com", None)]
    fn sends_an_external_site_to_the_system_browser(
        #[case] target: &str,
        #[case] dev_server: Option<&str>,
    ) {
        // Given a site the dashboard does not serve
        let dev_server = dev_server.map(url);

        // When the webview is asked to navigate to it
        let leaves = leaves_the_dashboard(&url(target), dev_server.as_ref());

        // Then it opens outside the app rather than replacing the dashboard
        assert!(leaves, "{target} was kept in the window");
    }

    #[test]
    fn leaves_a_non_web_scheme_to_the_webview() {
        // Given a target that is not a web page at all

        // When the webview is asked to navigate to it
        let leaves = leaves_the_dashboard(&url("mailto:someone@example.com"), None);

        // Then it is not treated as an external site — the webview handles it
        assert!(!leaves, "a mailto link was sent to the system browser");
    }
}
