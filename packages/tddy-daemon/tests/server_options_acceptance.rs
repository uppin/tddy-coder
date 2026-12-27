//! Acceptance: `run_server` takes its wiring as a `RunServerOptions` struct and serves exactly
//! the surface it served as twelve positional arguments — the bundle, the SPA fallback,
//! `/api/config` and the ConnectRPC route.
//!
//! The `docs/dev/todo/` entry that asked for this is closed and removed; the reasoning lives in
//! `docs/dev/changesets/2026-09-09-unbundle-host-worktree-services.md`.

use std::path::Path;
use std::time::Duration;

use async_trait::async_trait;
use serde_json::json;
use tddy_coder::web_server::{ClientAllowedAgent, ClientSandboxedCodebaseSupport};
use tddy_daemon::config::DaemonConfig;
use tddy_daemon::server::{run_server, serving_sandboxed_codebase_support, RunServerOptions};
use tddy_daemon_auth::auth::github_auth_flow;
use tddy_daemon_sandbox::workspace_tool_sandbox::workspace_sandbox_platform_support;
use tddy_rpc::{RpcMessage, RpcResult, RpcService, ServiceEntry};
use tddy_testing_commons::wait::eventually_awaiting;
use tempfile::TempDir;
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::oneshot;
use tokio::task::JoinHandle;

/// A bundle directory with the two files a served page is made of: the SPA entry point and one
/// asset it would load. Both carry a marker so a response can be attributed to a specific file.
fn a_web_bundle() -> TempDir {
    let bundle = tempfile::tempdir().expect("no temp directory for the bundle");
    std::fs::create_dir(bundle.path().join("assets"))
        .expect("the assets directory was not created");
    std::fs::write(
        bundle.path().join("index.html"),
        "<!doctype html><title>tddy</title>",
    )
    .expect("index.html was not written");
    std::fs::write(
        bundle.path().join("assets/app.js"),
        "export const app = 'tddy';",
    )
    .expect("the bundle asset was not written");
    bundle
}

/// Options that serve `bundle` on loopback with the full client-visible configuration a daemon
/// with LiveKit switched on would carry, so `/api/config` has something meaningful to serve.
fn options_serving(bundle: &Path, port: u16) -> RunServerOptions {
    RunServerOptions {
        host: "127.0.0.1".to_string(),
        port,
        bundle_path: bundle.to_path_buf(),
        rpc_entries: vec![],
        livekit_url: Some("wss://livekit.example".to_string()),
        common_room: Some("tddy-lobby".to_string()),
        livekit_enabled: true,
        daemon_instance_id: "udoo".to_string(),
        // A host that holds no jail, so the exact-payload test below stays a statement about the
        // keys the options carry. The capability's own tests set it explicitly.
        sandboxed_codebase: None,
        // A daemon with no `github:` block; the sign-in flow's own tests set it from a config.
        auth_flow: None,
        allowed_agents: vec![ClientAllowedAgent {
            id: "codex-acp".to_string(),
            label: "Codex ACP".to_string(),
        }],
        debug: Some("tddy:term:*".to_string()),
        lifecycle_telegram: None,
        metrics: None,
        shutdown_rx: None,
    }
}

/// A port that is free at this moment, so the server under test binds where the test looks.
async fn a_free_tcp_port() -> u16 {
    let listener = TcpListener::bind(("127.0.0.1", 0))
        .await
        .expect("no loopback port was available");
    listener
        .local_addr()
        .expect("the bound listener has no address")
        .port()
}

/// A running `run_server`: where to reach it, and how to stop it.
struct RunningServer {
    host: String,
    port: u16,
    stop: oneshot::Sender<()>,
    served: JoinHandle<anyhow::Result<()>>,
}

impl RunningServer {
    fn url(&self, path: &str) -> String {
        format!("http://{}:{}{}", self.host, self.port, path)
    }

    /// Fires the shutdown channel the options carried and asserts the server exited cleanly.
    async fn stop(self) {
        self.stop
            .send(())
            .expect("the server stopped listening for shutdown");
        self.served
            .await
            .expect("the server task panicked")
            .expect("run_server did not exit cleanly");
    }
}

/// `run_server` running with `options`, once it answers on the port they name.
///
/// The harness replaces `options.shutdown_rx` with its own channel, because stopping the server
/// is how every test in this file ends.
async fn a_server_running_with(options: RunServerOptions) -> RunningServer {
    let (stop, shutdown_rx) = oneshot::channel();
    let host = options.host.clone();
    let port = options.port;
    let served = tokio::spawn(run_server(RunServerOptions {
        shutdown_rx: Some(shutdown_rx),
        ..options
    }));

    // 5s: a safety net for a loaded machine's first bind, not an expected duration — the probe
    // returns as soon as the listener accepts, which is milliseconds locally.
    let address = format!("{host}:{port}");
    eventually_awaiting(
        "the server to accept connections",
        Duration::from_secs(5),
        || {
            let address = address.clone();
            async move {
                let reached: Result<(), String> = TcpStream::connect(&address)
                    .await
                    .map(|_| ())
                    .map_err(|error| format!("connecting to {address} failed: {error}"));
                reached
            }
        },
    )
    .await;

    RunningServer {
        host,
        port,
        stop,
        served,
    }
}

/// A service that answers every method with the request body, so the RPC route can be proven
/// without standing up a real daemon service.
struct EchoService;

#[async_trait]
impl RpcService for EchoService {
    async fn handle_rpc(&self, _service: &str, _method: &str, message: &RpcMessage) -> RpcResult {
        RpcResult::Unary(Ok(message.payload.clone()))
    }
}

async fn body_of(url: String) -> String {
    reqwest::get(&url)
        .await
        .unwrap_or_else(|error| panic!("GET {url} failed: {error}"))
        .text()
        .await
        .expect("the response had no readable body")
}

#[tokio::test]
async fn serves_the_bundle_index_at_the_root_path() {
    // Given
    let bundle = a_web_bundle();
    let port = a_free_tcp_port().await;
    let server = a_server_running_with(options_serving(bundle.path(), port)).await;

    // When
    let page = body_of(server.url("/")).await;

    // Then
    assert_eq!(page, "<!doctype html><title>tddy</title>");
    server.stop().await;
}

#[tokio::test]
async fn serves_a_bundle_asset_at_its_own_path() {
    // Given
    let bundle = a_web_bundle();
    let port = a_free_tcp_port().await;
    let server = a_server_running_with(options_serving(bundle.path(), port)).await;

    // When
    let asset = body_of(server.url("/assets/app.js")).await;

    // Then
    assert_eq!(asset, "export const app = 'tddy';");
    server.stop().await;
}

#[tokio::test]
async fn falls_back_to_the_bundle_index_for_a_client_side_route() {
    // Given
    let bundle = a_web_bundle();
    let port = a_free_tcp_port().await;
    let server = a_server_running_with(options_serving(bundle.path(), port)).await;

    // When
    let page = body_of(server.url("/sessions/some-session-id")).await;

    // Then
    assert_eq!(page, "<!doctype html><title>tddy</title>");
    server.stop().await;
}

#[tokio::test]
async fn serves_the_client_configuration_the_options_carry_at_api_config() {
    // Given
    let bundle = a_web_bundle();
    let port = a_free_tcp_port().await;
    let server = a_server_running_with(options_serving(bundle.path(), port)).await;

    // When
    let config: serde_json::Value = serde_json::from_str(&body_of(server.url("/api/config")).await)
        .expect("/api/config did not serve JSON");

    // Then
    assert_eq!(
        config,
        json!({
            "livekit_url": "wss://livekit.example",
            "common_room": "tddy-lobby",
            "livekit_enabled": true,
            "daemon_mode": true,
            "daemon_instance_id": "udoo",
            "allowed_agents": [{ "id": "codex-acp", "label": "Codex ACP" }],
            "debug": "tddy:term:*",
        })
    );
    server.stop().await;
}

#[tokio::test]
async fn tells_the_page_livekit_is_off_when_the_options_disable_it() {
    // Given
    let bundle = a_web_bundle();
    let port = a_free_tcp_port().await;
    let server = a_server_running_with(RunServerOptions {
        livekit_enabled: false,
        ..options_serving(bundle.path(), port)
    })
    .await;

    // When
    let config: serde_json::Value = serde_json::from_str(&body_of(server.url("/api/config")).await)
        .expect("/api/config did not serve JSON");

    // Then
    assert_eq!(config.get("livekit_enabled"), Some(&json!(false)));
    server.stop().await;
}

#[tokio::test]
async fn serves_the_jail_capability_the_options_carry_at_api_config() {
    // Given a daemon whose workspace jail confines filesystem writes outside the checkout
    let bundle = a_web_bundle();
    let port = a_free_tcp_port().await;
    let server = a_server_running_with(RunServerOptions {
        sandboxed_codebase: Some(ClientSandboxedCodebaseSupport {
            confines_filesystem: true,
        }),
        ..options_serving(bundle.path(), port)
    })
    .await;

    // When the page it serves reads the configuration it starts up with
    let config: serde_json::Value = serde_json::from_str(&body_of(server.url("/api/config")).await)
        .expect("/api/config did not serve JSON");

    // Then the capability is there under the same key the common-room advertisement publishes, so
    // a deployment with no common room can still offer the sandboxed-codebase placement
    assert_eq!(
        config.get("sandboxed_codebase"),
        Some(&json!({ "confines_filesystem": true }))
    );
    server.stop().await;
}

#[tokio::test]
async fn serves_the_jail_capability_of_a_host_whose_jail_shares_the_filesystem_root() {
    // Given a daemon whose jail confines process and network but not writes outside the checkout
    let bundle = a_web_bundle();
    let port = a_free_tcp_port().await;
    let server = a_server_running_with(RunServerOptions {
        sandboxed_codebase: Some(ClientSandboxedCodebaseSupport {
            confines_filesystem: false,
        }),
        ..options_serving(bundle.path(), port)
    })
    .await;

    // When the page it serves reads the configuration it starts up with
    let config: serde_json::Value = serde_json::from_str(&body_of(server.url("/api/config")).await)
        .expect("/api/config did not serve JSON");

    // Then it is offered the placement with the honest boolean, not withheld: what such a jail does
    // not confine is a caveat beside an enabled control, never a silent promise of confinement
    assert_eq!(
        config.get("sandboxed_codebase"),
        Some(&json!({ "confines_filesystem": false }))
    );
    server.stop().await;
}

#[tokio::test]
async fn omits_the_jail_capability_entirely_for_a_host_that_can_hold_no_jail() {
    // Given a daemon on a platform with no sandbox backend to hold a jail
    let bundle = a_web_bundle();
    let port = a_free_tcp_port().await;
    let server = a_server_running_with(RunServerOptions {
        sandboxed_codebase: None,
        ..options_serving(bundle.path(), port)
    })
    .await;

    // When the page it serves reads the configuration it starts up with
    let config: serde_json::Value = serde_json::from_str(&body_of(server.url("/api/config")).await)
        .expect("/api/config did not serve JSON");

    // Then the key is off the wire altogether, so a reader cannot mistake absent for "present and
    // confines nothing" — absent is a host that does not serve the placement
    assert_eq!(config.get("sandboxed_codebase"), None);
    server.stop().await;
}

/// A daemon configuration whose `github:` block is `github`, loaded the way the daemon loads its
/// own YAML. `None` leaves the block out.
fn a_daemon_config_with_github(github: Option<&str>) -> DaemonConfig {
    let dir = tempfile::tempdir().expect("no temp directory for the config");
    let path = dir.path().join("daemon.yaml");
    std::fs::write(&path, github.unwrap_or("")).expect("the config file was not written");
    // Every load needs a users.yaml beside the config; this daemon maps nobody
    std::fs::write(dir.path().join("users.yaml"), "[]\n").expect("the users file was not written");
    DaemonConfig::load_on(&tddy_fs::DiskFs, &path).expect("the config fixture did not load")
}

/// `/api/config` from a daemon started with `config`, its sign-in flow decided the way the daemon
/// binary decides it.
async fn api_config_of_a_daemon_configured_with(config: &DaemonConfig) -> serde_json::Value {
    let bundle = a_web_bundle();
    let port = a_free_tcp_port().await;
    let server = a_server_running_with(RunServerOptions {
        auth_flow: github_auth_flow(config),
        ..options_serving(bundle.path(), port)
    })
    .await;
    let served = serde_json::from_str(&body_of(server.url("/api/config")).await)
        .expect("/api/config did not serve JSON");
    server.stop().await;
    served
}

#[tokio::test]
async fn declares_the_device_flow_at_api_config_for_a_daemon_holding_only_a_client_id() {
    // Given a daemon holding a public client id and no secret — the desktop deployment
    let config =
        a_daemon_config_with_github(Some("github:\n  client_id: \"Iv1.0123456789abcdef\"\n"));

    // When the page it serves reads the configuration it starts up with
    let served = api_config_of_a_daemon_configured_with(&config).await;

    // Then it is told to sign in by the device flow, the only one a public client can complete
    assert_eq!(served.get("auth_flow"), Some(&json!("device")));
}

#[tokio::test]
async fn declares_the_redirect_flow_at_api_config_for_a_daemon_holding_a_client_secret() {
    // Given a daemon holding a client id and its secret — a confidential client
    let config = a_daemon_config_with_github(Some(
        "github:\n  client_id: \"Iv1.0123456789abcdef\"\n  client_secret: \"the-secret\"\n",
    ));

    // When the page it serves reads the configuration it starts up with
    let served = api_config_of_a_daemon_configured_with(&config).await;

    // Then it is told to sign in by the redirect flow, as such a daemon always has served
    assert_eq!(served.get("auth_flow"), Some(&json!("redirect")));
}

#[tokio::test]
async fn omits_the_sign_in_flow_at_api_config_for_a_daemon_without_github() {
    // Given a daemon with no `github:` block, so no auth service to sign in to
    let config = a_daemon_config_with_github(None);

    // When the page it serves reads the configuration it starts up with
    let served = api_config_of_a_daemon_configured_with(&config).await;

    // Then the key is off the wire: absent means this daemon serves no GitHub sign-in
    assert_eq!(served.get("auth_flow"), None);
}

#[test]
fn advertises_a_jail_capability_exactly_when_this_platform_can_hold_one() {
    // Given the platform check the start path itself consults before provisioning a jail
    let can_hold_a_jail = workspace_sandbox_platform_support().is_ok();

    // When the serving daemon describes itself to the page it hands out
    let advertised = serving_sandboxed_codebase_support().is_some();

    // Then it advertises the placement on exactly the hosts that would serve it, because both read
    // that one function — a host advertising a placement it would then refuse is not expressible
    assert_eq!(advertised, can_hold_a_jail);
}

#[cfg(target_os = "macos")]
#[test]
fn tells_the_page_a_macos_jail_confines_writes_outside_the_checkout() {
    // Given a macOS host, whose Seatbelt jail denies paths outside the trees it holds

    // When the serving daemon describes its jail to the page it hands out
    let support = serving_sandboxed_codebase_support().expect("macOS holds a workspace jail");

    // Then the page is told the filesystem is confined
    assert!(support.confines_filesystem);
}

#[cfg(target_os = "linux")]
#[test]
fn tells_the_page_a_linux_jail_does_not_confine_writes_outside_the_checkout() {
    // Given a Linux host, whose cgroups jail shares the host filesystem root
    // (docs/dev/todo/2026-06-28-tddy-sandbox-cgroups.md)

    // When the serving daemon describes its jail to the page it hands out
    let support = serving_sandboxed_codebase_support().expect("Linux holds a workspace jail");

    // Then the page is told the filesystem is not confined, so it states the caveat rather than
    // promising confinement the kernel does not give
    assert!(!support.confines_filesystem);
}

#[tokio::test]
async fn answers_the_rpc_route_with_a_service_the_options_carry() {
    // Given
    let bundle = a_web_bundle();
    let port = a_free_tcp_port().await;
    let server = a_server_running_with(RunServerOptions {
        rpc_entries: vec![ServiceEntry {
            name: "tddy.EchoService",
            service: std::sync::Arc::new(EchoService),
        }],
        ..options_serving(bundle.path(), port)
    })
    .await;

    // When
    let answer = reqwest::Client::new()
        .post(server.url("/rpc/tddy.EchoService/Echo"))
        .header("content-type", "application/json")
        .body(r#"{"ping":"hello"}"#)
        .send()
        .await
        .expect("the RPC request failed")
        .text()
        .await
        .expect("the RPC response had no readable body");

    // Then
    assert_eq!(answer, r#"{"ping":"hello"}"#);
    server.stop().await;
}
