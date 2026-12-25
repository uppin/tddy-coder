//! The private listener serves the daemon's metrics, and nothing else.

use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use tddy_metrics::{DaemonMetrics, MetricsServer, RpcCall, StartResult};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

/// Every family the registry starts with: its registered name, its metric type as the `# TYPE`
/// line names it, and — when a fresh registry already carries a sample — the exact name that
/// sample line carries. The exporter appends `_total` to counter sample names itself, so the
/// registered stem and the exposed sample name differ on purpose; a family registered with
/// `_total` would expose a doubled name.
const INITIAL_FAMILIES: [(&str, &str, Option<&str>); 7] = [
    ("tddy_build_info", "info", Some("tddy_build_info_info")),
    ("process_open_fds", "gauge", Some("process_open_fds")),
    ("tddy_sessions_active", "gauge", None),
    ("tddy_session_starts", "counter", None),
    ("tddy_rpc_requests", "counter", None),
    ("tddy_rpc_request_duration_seconds", "histogram", None),
    (
        "tddy_livekit_rooms_connected",
        "gauge",
        Some("tddy_livekit_rooms_connected"),
    ),
];

async fn a_running_metrics_listener(metrics: Arc<DaemonMetrics>) -> SocketAddr {
    let server = MetricsServer::bind("127.0.0.1:0".parse().unwrap(), metrics)
        .await
        .expect("the metrics listener binds");
    let addr = server.local_addr();
    tokio::spawn(server.serve(std::future::pending()));
    addr
}

async fn get(addr: SocketAddr, path: &str) -> String {
    let mut stream = tokio::net::TcpStream::connect(addr)
        .await
        .expect("connects");
    let request = format!("GET {path} HTTP/1.1\r\nHost: metrics\r\nConnection: close\r\n\r\n");
    stream.write_all(request.as_bytes()).await.unwrap();
    let mut response = String::new();
    tokio::time::timeout(Duration::from_secs(5), stream.read_to_string(&mut response))
        .await
        .expect("answers in time")
        .unwrap();
    response
}

#[tokio::test]
async fn the_metrics_listener_serves_every_initial_family() {
    let addr = a_running_metrics_listener(Arc::new(DaemonMetrics::new("1.2.3"))).await;

    let response = get(addr, "/metrics").await;

    assert!(response.starts_with("HTTP/1.1 200"), "{response}");
    for (family, kind, sample) in INITIAL_FAMILIES {
        assert!(
            response.contains(&format!("# TYPE {family} {kind}")),
            "missing `# TYPE {family} {kind}` in:\n{response}"
        );
        if let Some(sample) = sample {
            assert!(
                response.lines().any(|l| {
                    l.starts_with(sample)
                        && matches!(l[sample.len()..].chars().next(), Some('{') | Some(' '))
                }),
                "missing a `{sample}` sample line in:\n{response}"
            );
        }
    }
    assert!(
        !response.contains("_total_total"),
        "a counter's exposed name is doubled:\n{response}"
    );
    assert!(response.contains("version=\"1.2.3\""), "{response}");
}

#[tokio::test]
async fn only_the_metrics_path_is_served() {
    let addr = a_running_metrics_listener(Arc::new(DaemonMetrics::new("1.2.3"))).await;

    assert!(get(addr, "/metrics").await.starts_with("HTTP/1.1 200"));
    assert!(get(addr, "/").await.starts_with("HTTP/1.1 404"));
    assert!(get(addr, "/rpc").await.starts_with("HTTP/1.1 404"));
}

#[test]
fn an_rpc_call_is_counted_by_service_method_and_code() {
    let metrics = DaemonMetrics::new("1.2.3");
    let call = RpcCall {
        listener: tddy_metrics::listeners::WEB,
        service: "session.SessionService",
        method: "ListSessions",
        code: "ok",
    };

    metrics.rpc_completed(&call, Duration::from_millis(12));
    metrics.rpc_completed(&call, Duration::from_millis(30));

    let text = metrics.encode();
    assert!(
        text.lines()
            .any(|l| l.starts_with("tddy_rpc_requests_total{")
                && l.contains("service=\"session.SessionService\"")
                && l.contains("method=\"ListSessions\"")
                && l.contains("code=\"ok\"")
                && l.ends_with(" 2")),
        "{text}"
    );
    assert!(
        text.contains("tddy_rpc_request_duration_seconds_count"),
        "{text}"
    );
}

#[test]
fn session_starts_and_active_sessions_are_reported() {
    let metrics = DaemonMetrics::new("1.2.3");

    metrics.session_started(StartResult::Started);
    metrics.session_started(StartResult::Failed);
    metrics.set_sessions_active("agent", 3);
    metrics.set_livekit_rooms_connected(1);

    let text = metrics.encode();
    assert!(
        text.lines()
            .any(|l| l.starts_with("tddy_session_starts_total{")
                && l.contains("result=\"started\"")
                && l.ends_with(" 1")),
        "{text}"
    );
    assert!(
        text.lines()
            .any(|l| l.starts_with("tddy_session_starts_total{")
                && l.contains("result=\"failed\"")
                && l.ends_with(" 1")),
        "{text}"
    );
    assert!(
        text.lines().any(|l| l.starts_with("tddy_sessions_active{")
            && l.contains("kind=\"agent\"")
            && l.ends_with(" 3")),
        "{text}"
    );
    assert!(
        text.lines()
            .any(|l| l.starts_with("tddy_livekit_rooms_connected ") && l.ends_with(" 1")),
        "{text}"
    );
}

#[cfg(unix)]
#[test]
fn open_file_descriptors_are_sampled_at_scrape_time() {
    let metrics = DaemonMetrics::new("1.2.3");
    let fds: u64 = metrics
        .encode()
        .lines()
        .find(|l| l.starts_with("process_open_fds "))
        .and_then(|l| l.rsplit(' ').next())
        .and_then(|n| n.parse().ok())
        .expect("process_open_fds has a value");
    assert!(fds >= 3, "stdin/stdout/stderr at least, got {fds}");
}

/// The value of the sample line `<family>{…limit="<limit>"…} <value>` in `text`.
fn the_sample(text: &str, family: &str, limit: &str) -> Option<String> {
    text.lines()
        .find(|l| {
            l.starts_with(&format!("{family}{{")) && l.contains(&format!("limit=\"{limit}\""))
        })
        .and_then(|l| l.rsplit(' ').next())
        .map(str::to_string)
}

#[test]
fn registered_limits_are_served_as_limit_families() {
    // Given a lane of four permits with two in use, one refusal and one drop
    let limits = tddy_limits::LimitRegistry::new();
    let lane = limits.register(
        tddy_limits::LimitSpec::new("work_queue.query_branch_lane", tddy_limits::LimitKind::Pool)
            .with_capacity(4),
    );
    let _jobs = (lane.enter(), lane.enter());
    lane.record_rejected();
    lane.record_dropped();
    let metrics = DaemonMetrics::new("1.2.3").with_limits(limits);

    // When
    let text = metrics.encode();

    // Then
    let lane_name = "work_queue.query_branch_lane";
    assert_eq!(
        [
            the_sample(&text, "tddy_limit_capacity", lane_name),
            the_sample(&text, "tddy_limit_depth", lane_name),
            the_sample(&text, "tddy_limit_high_water", lane_name),
            the_sample(&text, "tddy_limit_rejected_total", lane_name),
            the_sample(&text, "tddy_limit_dropped_total", lane_name),
        ],
        [
            Some("4".to_string()),
            Some("2".to_string()),
            Some("2".to_string()),
            Some("1".to_string()),
            Some("1".to_string()),
        ],
        "{text}"
    );
}

#[tokio::test]
async fn an_instrumented_rpc_service_records_through_daemon_metrics() {
    use tddy_rpc::RpcService;

    // Given an instrumented empty roster wired to DaemonMetrics via RpcCallRecorder
    let metrics = Arc::new(DaemonMetrics::new("1.2.3"));
    let recorder = Arc::clone(&metrics) as Arc<dyn tddy_rpc::RpcCallRecorder>;
    let svc = tddy_rpc::InstrumentedRpcService::new(
        tddy_rpc::MultiRpcService::new(vec![]),
        recorder,
        tddy_metrics::listeners::WEB,
    );
    let message = tddy_rpc::RpcMessage::new(
        vec![],
        tddy_rpc::RequestMetadata::over(tddy_rpc::RequestTransport::Direct),
    );

    // When a call to a missing service is dispatched
    let result = svc.handle_rpc("no.SuchService", "Missing", &message).await;

    // Then the refusal passes through and DaemonMetrics records the call and its duration
    assert!(matches!(result, tddy_rpc::RpcResult::Unary(Err(_))));
    let text = metrics.encode();
    assert!(
        text.lines()
            .any(|l| l.starts_with("tddy_rpc_requests_total{")
                && l.contains("code=\"not_found\"")
                && l.contains("listener=\"web\"")
                && l.ends_with(" 1")),
        "{text}"
    );
    assert!(
        text.contains("tddy_rpc_request_duration_seconds_count"),
        "{text}"
    );
}
