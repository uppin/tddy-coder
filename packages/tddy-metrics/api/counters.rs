//! The daemon's counters and gauges, as the modules that feed or sample them see them.

use std::fmt::Debug;

use tddy_rpc::RpcCallRecorder;

/// How a session start ended, for `tddy_session_starts_total{result}`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StartResult {
    Started,
    Failed,
}

impl StartResult {
    /// The value of the `result` label.
    #[must_use]
    pub fn as_label(self) -> &'static str {
        match self {
            Self::Started => "started",
            Self::Failed => "failed",
        }
    }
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
    /// The value of the `room` label.
    #[must_use]
    pub fn as_label(self) -> &'static str {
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
    /// The value of the `phase` label.
    #[must_use]
    pub fn as_label(self) -> &'static str {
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
    /// The value of the `result` label.
    #[must_use]
    pub fn as_label(self) -> &'static str {
        match self {
            Self::Joined => "joined",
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

/// The daemon's registry, as the modules that count on it or sample it see it. It also counts the
/// RPC calls a listener serves ([`RpcCallRecorder`]).
pub trait MetricsRecorder: RpcCallRecorder + Debug + Send + Sync {
    /// A session start (`tddy_session_starts_total{result}`).
    fn session_started(&self, result: StartResult);

    /// A LiveKit reconnect phase in a room of `room` kind (`tddy_livekit_reconnects_total{room,phase}`).
    fn livekit_reconnect(&self, room: LiveKitRoomKind, phase: ReconnectPhase);

    /// A join attempt (`tddy_livekit_joins_total{room,result}`).
    fn livekit_join(&self, room: LiveKitRoomKind, result: JoinResult);

    /// A publish that failed (`tddy_livekit_publish_failures_total{topic}`).
    fn livekit_publish_failed(&self, topic: &str);

    /// A `set_metadata` that timed out (`tddy_livekit_set_metadata_timeouts_total{room}`).
    fn livekit_set_metadata_timed_out(&self, room: LiveKitRoomKind);

    /// How many LiveKit rooms this daemon has open (`tddy_livekit_rooms_connected`).
    fn set_livekit_rooms_connected(&self, count: i64);

    /// Every counter and gauge of the registry's own families.
    fn samples(&self) -> Vec<MetricSample>;
}
