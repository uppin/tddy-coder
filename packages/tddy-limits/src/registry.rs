//! The limit registry, its handles and readings.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

/// What kind of bounded resource a limit describes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LimitKind {
    /// Items waiting to be sent or processed.
    Queue,
    /// Workers or permits in use.
    Pool,
    /// Calls or messages started and not yet finished.
    Pending,
    /// Callers held back because their target is known to be failing.
    Breaker,
}

impl LimitKind {
    /// The kind's lowercase name, as exported in metric labels.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Queue => "queue",
            Self::Pool => "pool",
            Self::Pending => "pending",
            Self::Breaker => "breaker",
        }
    }
}

/// What a resource declares when it registers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LimitSpec {
    /// Dotted, stable name, e.g. `work_queue.query_branch_lane`.
    pub name: String,
    pub kind: LimitKind,
    /// The bound, when the resource has one.
    pub capacity: Option<u64>,
    /// Extra labels (low cardinality: a kind of room, not a room name).
    pub labels: Vec<(String, String)>,
}

impl LimitSpec {
    #[must_use]
    pub fn new(name: impl Into<String>, kind: LimitKind) -> Self {
        Self {
            name: name.into(),
            kind,
            capacity: None,
            labels: Vec::new(),
        }
    }

    #[must_use]
    pub fn with_capacity(mut self, capacity: u64) -> Self {
        self.capacity = Some(capacity);
        self
    }

    #[must_use]
    pub fn with_label(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
        self.labels.push((key.into(), value.into()));
        self
    }
}

/// One limit's values at the moment it was read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LimitReading {
    pub name: String,
    pub kind: LimitKind,
    pub labels: Vec<(String, String)>,
    pub capacity: Option<u64>,
    pub depth: u64,
    /// The deepest depth seen since the limit was registered.
    pub high_water: u64,
    /// Work refused because the limit was full.
    pub rejected_total: u64,
    /// Work accepted and later discarded (evicted, coalesced, abandoned).
    pub dropped_total: u64,
}

/// The shared state behind every clone of one [`LimitHandle`].
#[derive(Debug)]
struct LimitState {
    spec: LimitSpec,
    depth: AtomicU64,
    high_water: AtomicU64,
    rejected: AtomicU64,
    dropped: AtomicU64,
}

impl LimitState {
    fn new(spec: LimitSpec) -> Self {
        Self {
            spec,
            depth: AtomicU64::new(0),
            high_water: AtomicU64::new(0),
            rejected: AtomicU64::new(0),
            dropped: AtomicU64::new(0),
        }
    }

    fn reading(&self) -> LimitReading {
        LimitReading {
            name: self.spec.name.clone(),
            kind: self.spec.kind,
            labels: self.spec.labels.clone(),
            capacity: self.spec.capacity,
            depth: self.depth.load(Ordering::Relaxed),
            high_water: self.high_water.load(Ordering::Relaxed),
            rejected_total: self.rejected.load(Ordering::Relaxed),
            dropped_total: self.dropped.load(Ordering::Relaxed),
        }
    }
}

/// A set of registered limits.
#[derive(Debug, Clone, Default)]
pub struct LimitRegistry {
    limits: Arc<Mutex<Vec<std::sync::Weak<LimitState>>>>,
}

impl LimitRegistry {
    /// An empty registry of its own (tests, or a component that owns its registry).
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// The process-default registry production code registers into.
    #[must_use]
    pub fn process() -> Self {
        static PROCESS: OnceLock<LimitRegistry> = OnceLock::new();
        PROCESS.get_or_init(LimitRegistry::new).clone()
    }

    /// Register `spec`; the limit is reported until the last clone of the handle is dropped.
    #[must_use]
    pub fn register(&self, spec: LimitSpec) -> LimitHandle {
        let state = Arc::new(LimitState::new(spec));
        self.limits
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(Arc::downgrade(&state));
        LimitHandle { state }
    }

    /// Every live limit's current reading.
    #[must_use]
    pub fn readings(&self) -> Vec<LimitReading> {
        let mut limits = self.limits.lock().unwrap_or_else(PoisonError::into_inner);
        limits.retain(|weak| weak.strong_count() > 0);
        let mut readings: Vec<LimitReading> = limits
            .iter()
            .filter_map(|weak| weak.upgrade())
            .map(|state| state.reading())
            .collect();
        readings.sort_by(|a, b| a.name.cmp(&b.name).then_with(|| a.labels.cmp(&b.labels)));
        readings
    }
}

/// A registered limit. Clones share one limit; dropping the last clone deregisters it.
#[derive(Debug, Clone)]
pub struct LimitHandle {
    state: Arc<LimitState>,
}

impl LimitHandle {
    /// Set the depth outright (for resources that know their size, e.g. a map's length).
    pub fn set_depth(&self, depth: u64) {
        self.state.depth.store(depth, Ordering::Relaxed);
        self.state.high_water.fetch_max(depth, Ordering::Relaxed);
    }

    /// Count one unit of work in; the depth drops again when the guard is dropped.
    #[must_use]
    pub fn enter(&self) -> InFlight {
        let depth = self.state.depth.fetch_add(1, Ordering::Relaxed) + 1;
        self.state.high_water.fetch_max(depth, Ordering::Relaxed);
        InFlight {
            state: Arc::clone(&self.state),
        }
    }

    /// Count one piece of work refused because the limit was full.
    pub fn record_rejected(&self) {
        self.state.rejected.fetch_add(1, Ordering::Relaxed);
    }

    /// Count one piece of accepted work later discarded.
    pub fn record_dropped(&self) {
        self.state.dropped.fetch_add(1, Ordering::Relaxed);
    }

    /// This limit's current values.
    #[must_use]
    pub fn reading(&self) -> LimitReading {
        self.state.reading()
    }
}

/// One unit of work counted into a limit's depth until dropped.
#[derive(Debug)]
pub struct InFlight {
    state: Arc<LimitState>,
}

impl Drop for InFlight {
    fn drop(&mut self) {
        let _ = self
            .state
            .depth
            .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |depth| {
                depth.checked_sub(1)
            });
    }
}
