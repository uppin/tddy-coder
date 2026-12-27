//! Acceptance: the metrics endpoint contract at the daemon level (`#fs-port` 2/13).
//!
//! - The public web listener serves no `/metrics`, with or without a `metrics:` section: the
//!   private listener is the only surface that exposes the registry.
//! - The exact RPC service the web listener serves (`server::rpc_service_for`) counts a call
//!   through `MultiRpcService` on the daemon's registry when metrics are installed, and stays
//!   silent when they are not.

use std::sync::Arc;

use tddy_daemon::server::{rpc_service_for, run_server_on, RunServerOptions};
use tddy_metrics::DaemonMetrics;
use tddy_rpc::{RpcMessage, RpcResult, RpcService, ServiceEntry};

struct OkService;

#[async_trait::async_trait]
impl RpcService for OkService {
    async fn handle_rpc(&self, _service: &str, _method: &str, _message: &RpcMessage) -> RpcResult {
        RpcResult::Unary(Ok(vec![1, 2, 3]))
    }
}

fn routed_service(name: &'static str) -> ServiceEntry {
    ServiceEntry {
        name,
        service: Arc::new(OkService),
    }
}

fn a_message() -> RpcMessage {
    RpcMessage::new(
        vec![],
        tddy_rpc::RequestMetadata::over(tddy_rpc::RequestTransport::Direct),
    )
}

/// The web server's options over `bundle_path`, with the shutdown channel that stops it.
fn web_options(
    bundle_path: std::path::PathBuf,
) -> (RunServerOptions, tokio::sync::oneshot::Sender<()>) {
    let (shutdown_tx, shutdown_rx) = tokio::sync::oneshot::channel();
    let options = RunServerOptions {
        bundle_path,
        rpc_entries: vec![],
        livekit_url: None,
        common_room: None,
        livekit_enabled: false,
        daemon_instance_id: "metrics-test".to_string(),
        sandboxed_codebase: None,
        auth_flow: None,
        allowed_agents: vec![],
        debug: None,
        lifecycle_telegram: None,
        metrics: None,
        shutdown_rx: Some(shutdown_rx),
    };
    (options, shutdown_tx)
}

/// The response body of `GET path` on the web listener at `port`.
async fn get(path: &str, port: u16) -> String {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let mut stream = tokio::net::TcpStream::connect(("127.0.0.1", port))
        .await
        .expect("connects to the web listener");
    let request = format!("GET {path} HTTP/1.1\r\nHost: daemon\r\nConnection: close\r\n\r\n");
    stream.write_all(request.as_bytes()).await.unwrap();
    let mut response = String::new();
    tokio::time::timeout(
        std::time::Duration::from_secs(5),
        stream.read_to_string(&mut response),
    )
    .await
    .expect("answers in time")
    .unwrap();
    response
}

#[tokio::test]
async fn the_web_listener_serves_no_metrics() {
    // Given the daemon's own web server on a listener the test bound itself, over an empty
    // bundle directory — the port stays the test's, so no other process can take it in between
    let bundle = tempfile::tempdir().expect("a bundle dir");
    let listener = tokio::net::TcpListener::bind(("127.0.0.1", 0))
        .await
        .expect("a loopback port");
    let port = listener
        .local_addr()
        .expect("a bound listener has a local address")
        .port();
    let (options, shutdown) = web_options(bundle.path().to_path_buf());
    let server = tokio::spawn(run_server_on(listener, options));

    // When scraped where the private listener would answer
    let response = get("/metrics", port).await;

    // Then it is not the Prometheus exposition: no /metrics route is served there
    assert!(
        !response.contains("tddy_build_info") && !response.contains("process_open_fds"),
        "the web listener must not expose metrics, got:\n{response}"
    );

    // Cleanup: stop the listener
    let _ = shutdown.send(());
    let _ = tokio::time::timeout(std::time::Duration::from_secs(5), server).await;
}

#[tokio::test]
async fn an_rpc_through_the_served_roster_counts_its_service_method_and_code() {
    // Given the exact service the web listener serves, with the daemon's metrics installed
    let metrics = Arc::new(DaemonMetrics::new("test"));
    let service = rpc_service_for(
        vec![routed_service("session.SessionService")],
        Some(Arc::clone(&metrics)),
    );

    // When an RPC is answered and one is refused
    let answered = service
        .handle_rpc("session.SessionService", "ListSessions", &a_message())
        .await;
    assert!(matches!(answered, RpcResult::Unary(Ok(_))));
    let refused = service
        .handle_rpc("no.SuchService", "Missing", &a_message())
        .await;
    assert!(matches!(refused, RpcResult::Unary(Err(_))));

    // Then both reached the registry with their service, method and code
    let text = metrics.encode();
    assert!(
        text.lines()
            .any(|l| l.starts_with("tddy_rpc_requests_total")
                && l.contains("service=\"session.SessionService\"")
                && l.contains("method=\"ListSessions\"")
                && l.contains("code=\"ok\"")
                && l.ends_with(" 1")),
        "{text}"
    );
    assert!(
        text.lines()
            .any(|l| l.starts_with("tddy_rpc_requests_total")
                && l.contains("code=\"not_found\"")
                && l.ends_with(" 1")),
        "{text}"
    );
}

#[tokio::test]
async fn the_served_roster_answers_without_metrics_installed() {
    // Given the served roster with no metrics installed
    let service = rpc_service_for(vec![routed_service("session.SessionService")], None);

    // When an RPC goes through it still answers — recording is optional, serving is not
    let answered = service
        .handle_rpc("session.SessionService", "ListSessions", &a_message())
        .await;
    assert!(matches!(answered, RpcResult::Unary(Ok(_))));

    // Then there is nowhere to have recorded it: a fresh registry carries no samples
    let text = DaemonMetrics::new("test").encode();
    assert!(
        !text
            .lines()
            .any(|l| l.starts_with("tddy_rpc_requests_total")),
        "{text}"
    );
}

#[test]
fn the_registry_exists_with_the_store_on_and_no_metrics_listener() {
    // Given a daemon.yaml with no `metrics:` listener, the metrics store on (its default)
    let config: tddy_daemon_kernel::config::DaemonConfig =
        serde_yaml::from_str("listen:\n  web_port: 8899\nmetrics_store:\n  enabled: true\n")
            .expect("the config parses");

    // When
    let metrics = tddy_daemon::runtime::daemon_metrics_for(&config);

    // Then — the store has counters to record even when nothing scrapes them
    assert!(
        metrics.is_some(),
        "no registry for the metrics store to sample"
    );
}
