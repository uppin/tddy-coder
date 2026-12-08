use crate::session_room::patch_parse::select_sections;
use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};

/// One patch, and what a client needs to place it.
///
/// `patch` is the tick's diff **limited to `scoped_paths`** — a call's own files, not its window's.
/// A whole-tick delta is the same type with `scoped_paths` empty.
///
/// There is no cumulative variant: a client that has fallen behind resyncs by fetching the
/// session's WIP ref ([`publish_wip_ref`]), which git transfers incrementally.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ActivityDelta {
    pub seq: u64,
    pub prev_seq: u64,
    pub base_commit: String,
    pub patch: Vec<u8>,
    /// The paths this patch was limited to. Empty means the whole tick.
    pub scoped_paths: Vec<String>,
}

/// Which slice of a tick's diff to serve.
///
/// The three are exhaustive and disjoint by construction: every path a tick touched is claimed by
/// some call or by none, so [`Self::Call`] over every call plus [`Self::Residual`] reconstructs
/// [`Self::Tick`] exactly. That property is the whole reason `Residual` exists — without it, a
/// change no tool declared would be attributed to nobody and reach no one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DeltaScope {
    /// The paths the named call is credited with.
    #[default]
    Call,
    /// The paths of that tick claimed by no call at all.
    Residual,
    /// The whole tick, unscoped.
    Tick,
}

/// Why a delta could not be produced for a call.
///
/// Two variants rather than one because the client's response differs: an unknown call is a bug on
/// one side or the other, an aged-out delta is an ordinary reconcile. Collapsing them would make a
/// long-running mirror's normal recovery indistinguishable from a defect.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DeltaLookupError {
    UnknownCall { call_id: String },
    AgedOut { call_id: String, seq: u64 },
}

/// How many ticks of delta a hosted room keeps before the oldest falls out.
///
/// At the shipped `session_room.poll_interval_ms` (2 s) this is a little over two minutes of
/// history, which is the window in which a client that missed a broadcast can still be handed the
/// patch rather than having to recover. Beyond it there is nothing to buy: a client further behind
/// than this reconciles by fetching the WIP ref (AC12/AC13), which git transfers incrementally and
/// which is cheaper than the cumulative patch a longer ring would be standing in for.
pub const SESSION_DELTA_RING_TICKS: usize = 64;

/// How many bytes of patch a hosted room keeps across all the ticks it retains.
///
/// Sized so a full [`SESSION_DELTA_RING_TICKS`] window of ordinary editing — kilobytes a tick —
/// fits many times over, while one generated-file sweep or a rebase cannot make a single room the
/// largest thing in the daemon: a host runs one of these per hosted session, so this bound is
/// multiplied by every room open at once.
pub const SESSION_DELTA_RING_BYTES: usize = 16 * 1024 * 1024;

/// The bounded ring of recent tick deltas, and the `call_id → seq` index over it.
///
/// Bounded on both axes because neither alone is enough: a tick count bounds a busy session's
/// memory only if its patches are small, and a byte budget bounds a session that makes one enormous
/// change but not one that makes a million tiny ones.
#[derive(Debug)]
pub struct SessionDeltaStore {
    max_ticks: usize,
    max_bytes: usize,
    /// The retained ticks, oldest first.
    ticks: VecDeque<ActivityDelta>,
    /// `patch` bytes summed over [`Self::ticks`], carried alongside so eviction never walks the
    /// ring to find out whether it is still over budget.
    retained_bytes: usize,
    /// What each call declared, by the tick it landed in. Dropped with its tick: paths whose patch
    /// is gone can narrow nothing.
    claims: HashMap<u64, BTreeMap<String, Vec<String>>>,
    /// Which tick each call ever attributed belongs to, kept **after** that tick is evicted —
    /// which is the whole difference between [`DeltaLookupError::AgedOut`] and
    /// [`DeltaLookupError::UnknownCall`]. Forgetting a call along with its patch would make a long
    /// mirror's routine recovery indistinguishable from a defect on one side or the other.
    ///
    /// It costs a call id and a `u64` per tool call for as long as the room is open, and nothing
    /// more: the paths, which are the bulk of an attribution, live in `claims` and go with the tick.
    call_ticks: HashMap<String, u64>,
}

impl SessionDeltaStore {
    pub fn new(max_ticks: usize, max_bytes: usize) -> Self {
        Self {
            max_ticks,
            max_bytes,
            ticks: VecDeque::new(),
            retained_bytes: 0,
            claims: HashMap::new(),
            call_ticks: HashMap::new(),
        }
    }

    /// Record the delta produced by one tick, evicting oldest-first to stay within bounds.
    pub fn record(&mut self, delta: ActivityDelta) {
        let recorded_seq = delta.seq;
        self.retained_bytes = self.retained_bytes.saturating_add(delta.patch.len());
        self.ticks.push_back(delta);

        // Until *both* bounds hold, not either: a tick count bounds a busy session only if its
        // patches are small, and a byte budget bounds a session that makes one enormous change but
        // not one that makes a million tiny ones. A single patch bigger than the whole budget
        // therefore evicts itself, and a client asking for it is told it aged out — which is the
        // same fetch-the-WIP-ref reconcile as any other gap, rather than a bound that is not one.
        while !self.ticks.is_empty()
            && (self.ticks.len() > self.max_ticks || self.retained_bytes > self.max_bytes)
        {
            if let Some(evicted) = self.ticks.pop_front() {
                self.retained_bytes = self.retained_bytes.saturating_sub(evicted.patch.len());
                self.claims.remove(&evicted.seq);
            }
        }

        // Attributions for a tick that never arrived — a call credited to a window whose
        // measurement failed — would otherwise sit here for the life of the room. Anything older
        // than the oldest tick still held can serve nobody; anything newer is a call whose tick has
        // yet to be recorded, which is ordinary and must survive.
        let floor = self
            .ticks
            .front()
            .map(|tick| tick.seq)
            .unwrap_or_else(|| recorded_seq.saturating_add(1));
        self.claims.retain(|seq, _| *seq >= floor);
    }

    /// Credit a call with the paths it declared, in the tick it landed in.
    ///
    /// The paths are what narrow the tick's diff to this call. A call that declared none is still
    /// recorded — it belongs to the tick, and its delta is simply empty — so a lookup can tell
    /// "this call changed nothing it told us about" from "we have never heard of this call".
    pub fn attribute(&mut self, call_id: &str, seq: u64, changed_paths: &[String]) {
        self.call_ticks.insert(call_id.to_string(), seq);
        self.claims
            .entry(seq)
            .or_default()
            .insert(call_id.to_string(), changed_paths.to_vec());
    }

    /// The delta for `call_id` under `scope`: the tick's diff limited to that call's own paths
    /// ([`DeltaScope::Call`]), to the paths no call claimed ([`DeltaScope::Residual`]), or to
    /// nothing at all ([`DeltaScope::Tick`]).
    pub fn delta_for_call(
        &self,
        call_id: &str,
        scope: DeltaScope,
    ) -> Result<ActivityDelta, DeltaLookupError> {
        let seq = *self
            .call_ticks
            .get(call_id)
            .ok_or_else(|| DeltaLookupError::UnknownCall {
                call_id: call_id.to_string(),
            })?;
        let tick = self.tick(seq).ok_or_else(|| DeltaLookupError::AgedOut {
            call_id: call_id.to_string(),
            seq,
        })?;

        let (patch, scoped_paths) = match scope {
            DeltaScope::Call => {
                // A call that declared nothing gets nothing — never its window's other work.
                // Serving the whole tick here would credit this call with a neighbour's change and
                // have a client apply that change twice.
                let declared = self.declared_by(call_id, seq);
                let claimed: BTreeSet<&str> = declared.iter().map(String::as_str).collect();
                let (patch, _) =
                    select_sections(&tick.patch, |section| section.names_any_in(&claimed));
                (patch, declared)
            }
            DeltaScope::Residual => {
                let claimed = self.claimed_paths(seq);
                select_sections(&tick.patch, |section| !section.names_any_in(&claimed))
            }
            DeltaScope::Tick => (tick.patch.clone(), Vec::new()),
        };

        Ok(ActivityDelta {
            seq: tick.seq,
            prev_seq: tick.prev_seq,
            base_commit: tick.base_commit.clone(),
            patch,
            scoped_paths,
        })
    }

    /// The paths a tick touched that no call claimed.
    ///
    /// A `seq` the ring no longer holds is [`DeltaLookupError::AgedOut`] with no call to name: a
    /// tick that was never recorded and a tick that has been evicted are the same absence here, and
    /// both are answered by the same reconcile.
    pub fn residual_paths(&self, seq: u64) -> Result<Vec<String>, DeltaLookupError> {
        let tick = self.tick(seq).ok_or(DeltaLookupError::AgedOut {
            call_id: String::new(),
            seq,
        })?;
        let claimed = self.claimed_paths(seq);
        let (_, paths) = select_sections(&tick.patch, |section| !section.names_any_in(&claimed));
        Ok(paths)
    }

    /// How many ticks are currently retained.
    pub fn len(&self) -> usize {
        self.ticks.len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    fn tick(&self, seq: u64) -> Option<&ActivityDelta> {
        self.ticks.iter().find(|tick| tick.seq == seq)
    }

    /// The paths one call declared in `seq`, empty when it declared none.
    fn declared_by(&self, call_id: &str, seq: u64) -> Vec<String> {
        self.claims
            .get(&seq)
            .and_then(|claims| claims.get(call_id))
            .cloned()
            .unwrap_or_default()
    }

    /// Every path any call declared in `seq` — what the residual is the complement of.
    fn claimed_paths(&self, seq: u64) -> BTreeSet<&str> {
        self.claims
            .get(&seq)
            .into_iter()
            .flat_map(|claims| claims.values())
            .flatten()
            .map(String::as_str)
            .collect()
    }
}
