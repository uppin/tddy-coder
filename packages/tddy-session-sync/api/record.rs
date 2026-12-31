//! What a mirror does about one activity record.

/// What the syncer does about one activity record.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RecordDecision {
    /// Fetch this tick's patch, addressed by the call that reported it.
    FetchDelta { call_id: String, seq: u64 },
    /// Nothing to fetch, and why — every one of these is logged rather than passed over in silence.
    Ignore(IgnoreReason),
}

/// Why a record produced no fetch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IgnoreReason {
    /// `activity_seq` is 0: no poll tick has measured this call yet, so its patch does not exist.
    /// The tick that covers it will be reported by a later record.
    NoTickYet,
    /// The mirror is already at or past this tick — the ordinary case for the second, third and
    /// fourth call of one poll window.
    AlreadyApplied { seq: u64, last_seq: u64 },
    /// The record carries no `call_id`, and a delta request has nothing else to address.
    Unaddressable { seq: u64 },
}

impl std::fmt::Display for IgnoreReason {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            IgnoreReason::NoTickYet => {
                write!(f, "no poll tick has measured this call yet")
            }
            IgnoreReason::AlreadyApplied { seq, last_seq } => write!(
                f,
                "tick {seq} is already applied; the mirror is at {last_seq}"
            ),
            IgnoreReason::Unaddressable { seq } => write!(
                f,
                "the record for tick {seq} carries no call_id, so its delta cannot be addressed"
            ),
        }
    }
}
