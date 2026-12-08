use crate::MetricSample;
use prometheus_client::encoding::EncodeLabelSet;
use prometheus_client::metrics::counter::Counter;
use prometheus_client::metrics::family::{Family, MetricConstructor};
use prometheus_client::metrics::gauge::Gauge;
use prometheus_client::metrics::histogram::Histogram;
use std::collections::BTreeSet;
use std::sync::{Mutex, MutexGuard};

#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, EncodeLabelSet)]
pub(crate) struct StartLabels {
    pub(crate) result: &'static str,
}

#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, EncodeLabelSet)]
pub(crate) struct ActiveLabels {
    pub(crate) kind: String,
}

#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, EncodeLabelSet)]
pub(crate) struct RpcLabels {
    pub(crate) service: String,
    pub(crate) method: String,
    pub(crate) code: String,
    pub(crate) listener: String,
}

#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, EncodeLabelSet)]
pub(crate) struct ReconnectLabels {
    pub(crate) room: &'static str,
    pub(crate) phase: &'static str,
}

#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, EncodeLabelSet)]
pub(crate) struct JoinLabels {
    pub(crate) room: &'static str,
    pub(crate) result: &'static str,
}

#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, EncodeLabelSet)]
pub(crate) struct PublishLabels {
    pub(crate) topic: String,
}

#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, EncodeLabelSet)]
pub(crate) struct RoomKindLabels {
    pub(crate) room: &'static str,
}

impl LabelPairs for StartLabels {
    fn pairs(&self) -> Vec<(String, String)> {
        vec![("result".to_string(), self.result.to_string())]
    }
}

impl LabelPairs for ActiveLabels {
    fn pairs(&self) -> Vec<(String, String)> {
        vec![("kind".to_string(), self.kind.clone())]
    }
}

impl LabelPairs for RpcLabels {
    fn pairs(&self) -> Vec<(String, String)> {
        vec![
            ("service".to_string(), self.service.clone()),
            ("method".to_string(), self.method.clone()),
            ("code".to_string(), self.code.clone()),
            ("listener".to_string(), self.listener.clone()),
        ]
    }
}

impl LabelPairs for ReconnectLabels {
    fn pairs(&self) -> Vec<(String, String)> {
        vec![
            ("room".to_string(), self.room.to_string()),
            ("phase".to_string(), self.phase.to_string()),
        ]
    }
}

impl LabelPairs for JoinLabels {
    fn pairs(&self) -> Vec<(String, String)> {
        vec![
            ("room".to_string(), self.room.to_string()),
            ("result".to_string(), self.result.to_string()),
        ]
    }
}

impl LabelPairs for PublishLabels {
    fn pairs(&self) -> Vec<(String, String)> {
        vec![("topic".to_string(), self.topic.clone())]
    }
}

impl LabelPairs for RoomKindLabels {
    fn pairs(&self) -> Vec<(String, String)> {
        vec![("room".to_string(), self.room.to_string())]
    }
}

/// The RPC-duration buckets (Go-client defaults): 5 ms to 10 s, covering a fast local call to a
/// slow proxied one.
#[derive(Clone, Debug)]
pub(crate) struct RpcDurationBuckets;

impl MetricConstructor<Histogram> for RpcDurationBuckets {
    fn new_metric(&self) -> Histogram {
        Histogram::new([
            0.005, 0.01, 0.025, 0.05, 0.1, 0.25, 0.5, 1.0, 2.5, 5.0, 10.0,
        ])
    }
}

/// The (label, value) pairs of a label set, in declaration order — what [`DaemonMetrics::samples`]
/// reports.
//
// TODO(bounds-sweep): widened from private to `pub(crate)` by hand after the labels split — the
// engine widened `Counted`/`SeenGauge` and their methods to `pub(crate)` (their callers stayed in
// lib.rs) but left this bounding trait private, which `clippy -D warnings` rejects as
// `private_bounds`. The engine's compile gate runs `cargo check`, not clippy, so it missed it.
// This is a build fix after a move, not moved code.
pub(crate) trait LabelPairs: Sized + Clone + Ord {
    fn pairs(&self) -> Vec<(String, String)>;
}

/// A counter family plus every label set it has counted, so `samples()` can enumerate the series
/// it holds — the registry has no iteration API.
#[derive(Debug)]
pub(crate) struct Counted<L> {
    family: Family<L, Counter>,
    seen: Mutex<BTreeSet<L>>,
}

impl<L> Counted<L>
where
    L: EncodeLabelSet + Clone + Ord + std::hash::Hash + LabelPairs,
{
    pub(crate) fn new(family: Family<L, Counter>) -> Self {
        Self {
            family,
            seen: Mutex::new(BTreeSet::new()),
        }
    }

    pub(crate) fn bump(&self, labels: &L) {
        self.family.get_or_create(labels).inc();
        let mut seen = self.lock_seen();
        seen.insert(labels.clone());
    }

    pub(crate) fn samples(&self, name: &str) -> Vec<MetricSample> {
        let seen = self.lock_seen();
        seen.iter()
            .map(|labels| MetricSample {
                name: name.to_string(),
                labels: labels.pairs(),
                value: self.family.get_or_create(labels).get() as f64,
                counter: true,
            })
            .collect()
    }

    fn lock_seen(&self) -> MutexGuard<'_, BTreeSet<L>> {
        self.seen
            .lock()
            .expect("a counter family's seen-set lock cannot be poisoned by a panic in a caller")
    }
}

/// A gauge family labelled the same way, with the label sets it has been set for.
#[derive(Debug)]
pub(crate) struct SeenGauge<L> {
    family: Family<L, Gauge>,
    seen: Mutex<BTreeSet<L>>,
}

impl<L> SeenGauge<L>
where
    L: EncodeLabelSet + Clone + Ord + std::hash::Hash + LabelPairs,
{
    pub(crate) fn new(family: Family<L, Gauge>) -> Self {
        Self {
            family,
            seen: Mutex::new(BTreeSet::new()),
        }
    }

    pub(crate) fn set(&self, labels: &L, value: i64) {
        self.family.get_or_create(labels).set(value);
        self.seen
            .lock()
            .expect("a gauge family's seen-set lock cannot be poisoned by a panic in a caller")
            .insert(labels.clone());
    }

    pub(crate) fn samples(&self, name: &str) -> Vec<MetricSample> {
        let seen = self
            .seen
            .lock()
            .expect("a gauge family's seen-set lock cannot be poisoned by a panic in a caller");
        seen.iter()
            .map(|labels| MetricSample {
                name: name.to_string(),
                labels: labels.pairs(),
                value: self.family.get_or_create(labels).get() as f64,
                counter: false,
            })
            .collect()
    }
}
