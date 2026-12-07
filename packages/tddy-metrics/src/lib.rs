//! The daemon's Prometheus metrics.
//!
//! [`DaemonMetrics`] owns one registry per daemon instance (no global state, so two in-process
//! daemons in a test never share counters). [`MetricsServer`] serves it as `GET /metrics` on a
//! listener of its own — `metrics.listen` in `daemon.yaml` — never on the public web port.

mod labels;
mod limits;
pub mod process_stats;
pub mod process_tree;

use std::future::Future;
use std::io;
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use crate::labels::ActiveLabels;
use crate::labels::Counted;
use crate::labels::JoinLabels;
use crate::labels::PublishLabels;
use crate::labels::ReconnectLabels;
use crate::labels::RoomKindLabels;
use crate::labels::RpcDurationBuckets;
use crate::labels::RpcLabels;
use crate::labels::SeenGauge;
use crate::labels::StartLabels;
use crate::limits::encode_limits;
use axum::{http::StatusCode, routing::get, Router};
use prometheus_client::encoding::text::encode;
use prometheus_client::encoding::EncodeLabelSet;
use prometheus_client::metrics::counter::Counter;
use prometheus_client::metrics::family::Family;
use prometheus_client::metrics::gauge::Gauge;
use prometheus_client::metrics::histogram::Histogram;
use prometheus_client::metrics::info::Info;
use prometheus_client::registry::{Registry, Unit};

/// How a session start ended, for `tddy_session_starts_total{result}`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StartResult {
    Started,
    Failed,
}

/// The serving paths an RPC can arrive on, as the `listener` label names them.
pub mod listeners {
    /// The daemon's public web listener (`/rpc`).
    pub const WEB: &str = "web";
    /// Tddy Desktop's in-process service.
    pub const DESKTOP: &str = "desktop";
    /// The common room's LiveKit RPC participant.
    pub const LIVEKIT_ROSTER: &str = "livekit";
    /// The daemon's local Unix socket.
    pub const LOCAL_SOCKET: &str = "local";
    /// A session's agent-tool socket.
    pub const AGENT_SOCKET: &str = "agent";
}

/// Which kind of LiveKit room an event belongs to — a kind, never a room name, so the label set
/// stays bounded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LiveKitRoomKind {
    Common,
    Session,
    Terminal,
}

impl LiveKitRoomKind {
    fn as_label(self) -> &'static str {
        match self {
            Self::Common => "common",
            Self::Session => "session",
            Self::Terminal => "terminal",
        }
    }
}

/// The phases of a LiveKit reconnect, as the SDK reports them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReconnectPhase {
    Reconnecting,
    Reconnected,
    Disconnected,
}

impl ReconnectPhase {
    fn as_label(self) -> &'static str {
        match self {
            Self::Reconnecting => "reconnecting",
            Self::Reconnected => "reconnected",
            Self::Disconnected => "disconnected",
        }
    }
}

/// How a join attempt ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JoinResult {
    Joined,
    Failed,
}

impl JoinResult {
    fn as_label(self) -> &'static str {
        match self {
            Self::Joined => "joined",
            Self::Failed => "failed",
        }
    }
}

impl StartResult {
    fn as_label(self) -> &'static str {
        match self {
            Self::Started => "started",
            Self::Failed => "failed",
        }
    }
}

/// One value of the registry, for a sampler that records it elsewhere (`tddy-metrics-store`).
#[derive(Debug, Clone, PartialEq)]
pub struct MetricSample {
    pub name: String,
    pub labels: Vec<(String, String)>,
    pub value: f64,
    /// A running total rather than a level.
    pub counter: bool,
}

/// One RPC call, for `tddy_rpc_requests_total` and `tddy_rpc_request_duration_seconds`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RpcCall<'a> {
    pub service: &'a str,
    pub method: &'a str,
    /// The serving path it arrived on ([`listeners`]).
    pub listener: &'a str,
    /// The Connect / gRPC status code name, e.g. `ok`, `not_found`.
    pub code: &'a str,
}

/// The daemon's metric families.
#[derive(Debug)]
pub struct DaemonMetrics {
    registry: Registry,
    session_starts: Counted<StartLabels>,
    sessions_active: SeenGauge<ActiveLabels>,
    rpc_requests: Counted<RpcLabels>,
    rpc_durations: Family<RpcLabels, Histogram, RpcDurationBuckets>,
    livekit_reconnects: Counted<ReconnectLabels>,
    livekit_joins: Counted<JoinLabels>,
    livekit_publish_failures: Counted<PublishLabels>,
    livekit_set_metadata_timeouts: Counted<RoomKindLabels>,
    livekit_rooms: Gauge,
    open_fds: Gauge,
    limits: Option<tddy_limits::LimitRegistry>,
}

impl DaemonMetrics {
    /// A registry holding every initial family, `tddy_build_info{version}` set to 1.
    #[must_use]
    pub fn new(build_version: &str) -> Self {
        let mut registry = Registry::default();

        let build_info = Info::new(vec![("version".to_string(), build_version.to_string())]);
        registry.register(
            "tddy_build_info",
            "The daemon build this registry belongs to, as a version label.",
            build_info,
        );

        let open_fds = Gauge::default();
        registry.register(
            "process_open_fds",
            "Open file descriptors of the daemon process, sampled at scrape time.",
            open_fds.clone(),
        );

        let session_starts = Family::<StartLabels, Counter>::default();
        registry.register(
            "tddy_session_starts",
            "Session starts by outcome.",
            session_starts.clone(),
        );

        let sessions_active = Family::<ActiveLabels, Gauge>::default();
        registry.register(
            "tddy_sessions_active",
            "Sessions currently held by kind.",
            sessions_active.clone(),
        );

        let rpc_requests = Family::<RpcLabels, Counter>::default();
        registry.register(
            "tddy_rpc_requests",
            "RPC calls by service, method, status code and serving listener.",
            rpc_requests.clone(),
        );

        // Registered without the unit suffix: the registry appends `_seconds` itself.
        let rpc_durations =
            Family::<RpcLabels, Histogram, RpcDurationBuckets>::new_with_constructor(
                RpcDurationBuckets,
            );
        registry.register_with_unit(
            "tddy_rpc_request_duration",
            "RPC dispatch latency by service, method, status code and serving listener.",
            Unit::Seconds,
            rpc_durations.clone(),
        );

        let livekit_reconnects = Family::<ReconnectLabels, Counter>::default();
        registry.register(
            "tddy_livekit_reconnects",
            "LiveKit reconnect phases by room kind.",
            livekit_reconnects.clone(),
        );

        let livekit_joins = Family::<JoinLabels, Counter>::default();
        registry.register(
            "tddy_livekit_joins",
            "LiveKit room join attempts by room kind and outcome.",
            livekit_joins.clone(),
        );

        let livekit_publish_failures = Family::<PublishLabels, Counter>::default();
        registry.register(
            "tddy_livekit_publish_failures",
            "Failed LiveKit data publishes by topic.",
            livekit_publish_failures.clone(),
        );

        let livekit_set_metadata_timeouts = Family::<RoomKindLabels, Counter>::default();
        registry.register(
            "tddy_livekit_set_metadata_timeouts",
            "LiveKit set_metadata calls that timed out, by room kind.",
            livekit_set_metadata_timeouts.clone(),
        );

        let livekit_rooms = Gauge::default();
        registry.register(
            "tddy_livekit_rooms_connected",
            "LiveKit rooms this daemon currently has open.",
            livekit_rooms.clone(),
        );

        Self {
            registry,
            session_starts: Counted::new(session_starts),
            sessions_active: SeenGauge::new(sessions_active),
            rpc_requests: Counted::new(rpc_requests),
            rpc_durations,
            livekit_reconnects: Counted::new(livekit_reconnects),
            livekit_joins: Counted::new(livekit_joins),
            livekit_publish_failures: Counted::new(livekit_publish_failures),
            livekit_set_metadata_timeouts: Counted::new(livekit_set_metadata_timeouts),
            livekit_rooms,
            open_fds,
            limits: None,
        }
    }

    /// Serve every limit registered with `limits` as the `tddy_limit_*` families: capacity,
    /// depth, high-water mark, rejected and dropped totals, labelled `limit` (plus the limit's own
    /// labels), read at scrape time.
    #[must_use]
    pub fn with_limits(mut self, limits: tddy_limits::LimitRegistry) -> Self {
        self.limits = Some(limits);
        self
    }

    pub fn session_started(&self, result: StartResult) {
        self.session_starts.bump(&StartLabels {
            result: result.as_label(),
        });
    }

    pub fn set_sessions_active(&self, kind: &str, count: i64) {
        self.sessions_active.set(
            &ActiveLabels {
                kind: kind.to_string(),
            },
            count,
        );
    }

    pub fn rpc_completed(&self, call: &RpcCall<'_>, elapsed: Duration) {
        let labels = RpcLabels {
            service: call.service.to_string(),
            method: call.method.to_string(),
            code: call.code.to_string(),
            listener: call.listener.to_string(),
        };
        self.rpc_requests.bump(&labels);
        self.rpc_durations
            .get_or_create(&labels)
            .observe(elapsed.as_secs_f64());
    }

    /// A LiveKit reconnect phase in a room of `room` kind (`tddy_livekit_reconnects_total{room,phase}`).
    pub fn livekit_reconnect(&self, room: LiveKitRoomKind, phase: ReconnectPhase) {
        self.livekit_reconnects.bump(&ReconnectLabels {
            room: room.as_label(),
            phase: phase.as_label(),
        });
    }

    /// A join attempt (`tddy_livekit_joins_total{room,result}`).
    pub fn livekit_join(&self, room: LiveKitRoomKind, result: JoinResult) {
        self.livekit_joins.bump(&JoinLabels {
            room: room.as_label(),
            result: result.as_label(),
        });
    }

    /// A publish that failed (`tddy_livekit_publish_failures_total{topic}`).
    pub fn livekit_publish_failed(&self, topic: &str) {
        self.livekit_publish_failures.bump(&PublishLabels {
            topic: topic.to_string(),
        });
    }

    /// A `set_metadata` that timed out (`tddy_livekit_set_metadata_timeouts_total{room}`).
    pub fn livekit_set_metadata_timed_out(&self, room: LiveKitRoomKind) {
        self.livekit_set_metadata_timeouts.bump(&RoomKindLabels {
            room: room.as_label(),
        });
    }

    /// Every counter and gauge of this registry's own families, for the metrics store's sampler —
    /// the scrape-time gauges (`process_open_fds`), the latency histogram and the limit families
    /// are recorded by their own sources.
    #[must_use]
    pub fn samples(&self) -> Vec<MetricSample> {
        let mut samples = Vec::new();
        samples.extend(self.session_starts.samples("tddy_session_starts_total"));
        samples.extend(self.sessions_active.samples("tddy_sessions_active"));
        samples.extend(self.rpc_requests.samples("tddy_rpc_requests_total"));
        samples.extend(
            self.livekit_reconnects
                .samples("tddy_livekit_reconnects_total"),
        );
        samples.extend(self.livekit_joins.samples("tddy_livekit_joins_total"));
        samples.extend(
            self.livekit_publish_failures
                .samples("tddy_livekit_publish_failures_total"),
        );
        samples.extend(
            self.livekit_set_metadata_timeouts
                .samples("tddy_livekit_set_metadata_timeouts_total"),
        );
        samples.push(MetricSample {
            name: "tddy_livekit_rooms_connected".to_string(),
            labels: Vec::new(),
            value: self.livekit_rooms.get() as f64,
            counter: false,
        });
        samples
    }

    pub fn set_livekit_rooms_connected(&self, count: i64) {
        self.livekit_rooms.set(count);
    }

    /// The registry in the OpenMetrics text format, with `process_open_fds` sampled now — so a
    /// direct call and an HTTP scrape read the same current value.
    #[must_use]
    pub fn encode(&self) -> String {
        self.open_fds.set(count_open_fds() as i64);
        let mut buffer = String::new();
        encode(&mut buffer, &self.registry).expect("encoding metrics to a string cannot fail");
        if let Some(limits) = &self.limits {
            buffer.push_str(&encode_limits(&limits.readings()));
        }
        buffer
    }
}

fn count_open_fds() -> u64 {
    // The read itself holds one fd while counting, so this reads one high — fine for a gauge.
    crate::process_stats::ProcessStats::sample()
        .map(|snapshot| snapshot.open_fds)
        .unwrap_or(0)
}

/// The private metrics listener.
#[derive(Debug)]
pub struct MetricsServer {
    listener: tokio::net::TcpListener,
    metrics: Arc<DaemonMetrics>,
}

impl MetricsServer {
    /// Bind `addr` (port 0 picks a free one).
    pub async fn bind(addr: SocketAddr, metrics: Arc<DaemonMetrics>) -> io::Result<Self> {
        let listener = tokio::net::TcpListener::bind(addr).await?;
        Ok(Self { listener, metrics })
    }

    #[must_use]
    pub fn local_addr(&self) -> SocketAddr {
        self.listener
            .local_addr()
            .expect("a bound listener has a local address")
    }

    /// Serve `GET /metrics` (everything else 404) until `shutdown` resolves.
    pub async fn serve(
        self,
        shutdown: impl Future<Output = ()> + Send + 'static,
    ) -> io::Result<()> {
        let metrics = Arc::clone(&self.metrics);
        let app = Router::new()
            .route(
                "/metrics",
                get(move || {
                    let metrics = Arc::clone(&metrics);
                    async move {
                        (
                            [(
                                axum::http::header::CONTENT_TYPE,
                                "text/plain; version=0.0.4",
                            )],
                            metrics.encode(),
                        )
                    }
                }),
            )
            .fallback(|| async { (StatusCode::NOT_FOUND, "not found") });
        axum::serve(self.listener, app)
            .with_graceful_shutdown(shutdown)
            .await
            .map_err(io::Error::other)
    }
}
