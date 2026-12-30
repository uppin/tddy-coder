use crate::session_room::delta_store::ActivityDelta;
use log::warn;
use std::collections::HashMap;
use tddy_changeset_api::api::agent_activity::{AgentActivityRecord, STATUS_RUNNING};

/// Which rows of a session's activity log a room has already put on the wire.
///
/// Keyed by call rather than by line, because the activity log is coalesced by
/// `call_id`: a call appears once, in its latest state, so "which rows are new" can never be a count
/// of lines read. Each call is remembered together with whether the row that went out for it was its
/// terminal one — a call is written twice, `running` when it starts and `completed`/`error` when it
/// finishes, and a plain seen-set would either leave a client watching a call that has long since
/// finished, or re-broadcast every retained call on every tick.
///
/// It costs a call id and a bool per tool call for as long as the room is open, which is what
/// [`SessionDeltaStore::call_ticks`] costs for the same reason: a call the log's tail cap has
/// dropped can no longer be read back, so forgetting it would only trade memory for the risk of
/// broadcasting it twice.
#[derive(Debug, Default)]
pub struct BroadcastActivityRows {
    /// `call_id` → whether the row already broadcast for that call was its terminal one.
    handled: HashMap<String, bool>,
}

impl BroadcastActivityRows {
    /// True when this exact row has already gone out: the same call, in the same state.
    ///
    /// A call whose running row went out is *not* already broadcast once its terminal row appears —
    /// that row supersedes it and carries the result — but it is once that terminal row has gone
    /// out, because a finished call produces no further rows.
    pub fn already_broadcast(&self, record: &AgentActivityRecord) -> bool {
        match self.handled.get(&record.call_id) {
            Some(broadcast_terminal) => *broadcast_terminal || !is_terminal(record),
            None => false,
        }
    }

    /// Remember that `record` went out, in the state it went out in.
    pub fn mark_broadcast(&mut self, record: &AgentActivityRecord) {
        self.handled
            .insert(record.call_id.clone(), is_terminal(record));
    }
}

/// Whether a row is the last one its call will ever produce.
///
/// By excluding `running` rather than by naming `completed` and `error`, so a status this build has
/// never seen is treated as a call that is over and broadcast once — where treating it as still
/// running would re-broadcast it on every tick for the life of the room.
fn is_terminal(record: &AgentActivityRecord) -> bool {
    record.status != STATUS_RUNNING
}

/// Where a tick can put the calls it found, which is what makes a record's delta resolvable at all.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TickAttributionTarget {
    /// The delta this tick recorded, under `seq`: the checkout moved and its patch holds whatever
    /// these calls changed.
    ThisTicksDelta { seq: u64 },
    /// The checkout did not move, so there is no delta for a call to belong to and one has to be
    /// made: an **empty** delta at `next_seq`, on the commit the checkout is standing on.
    ///
    /// Empty rather than absent, because the two are different answers. A call that changed nothing
    /// is one frame with an empty patch (AC9); a call with no delta at all is
    /// [`DeltaLookupError::UnknownCall`], which a client reads as a defect rather than as "that call
    /// touched nothing".
    AnEmptyDelta { next_seq: u64, base_commit: String },
    /// This room measures no checkout of its own — split placement, where the files are on the
    /// codebase daemon. Its records still go out, because the room is where a participant learns
    /// what the agent did, but they carry `activity_seq` 0, the wire's "no tick has covered it yet":
    /// a seq naming a delta this room never recorded would send every client to reconcile against a
    /// ring that has nothing in it.
    NoCheckout,
}

/// What one tick does with the tail of its session's activity log.
#[derive(Debug, Default, PartialEq)]
pub struct TickActivity {
    /// The records to broadcast, each stamped with the seq of the delta that covers it.
    pub broadcast: Vec<AgentActivityRecord>,
    /// The delta the tick has to record before those records resolve to anything — always empty,
    /// always at the seq they were stamped with. `None` when the tick recorded a delta of its own,
    /// when there is nothing new to attribute, or when there is no checkout to attribute against.
    pub empty_delta: Option<ActivityDelta>,
}

/// The rows of `log` a tick has to broadcast, each attributed to the delta that covers it, and the
/// delta that has to be recorded for that attribution to mean anything.
///
/// The whole per-tick decision, with the log read, the ring and the broadcast left to the caller —
/// so what a tick decides is testable without a room, a checkout or a LiveKit connection.
///
/// A tick with nothing new to say numbers nothing: an empty delta per idle tick would consume the
/// sequence a client de-duplicates by at the poll rate, and every one of those numbers would read as
/// a delta that never arrived.
pub fn tick_activity(
    already_broadcast: &BroadcastActivityRows,
    log: &[AgentActivityRecord],
    target: &TickAttributionTarget,
) -> TickActivity {
    let mut broadcast: Vec<AgentActivityRecord> = log
        .iter()
        .filter(|record| !already_broadcast.already_broadcast(record))
        .cloned()
        .collect();
    if broadcast.is_empty() {
        return TickActivity::default();
    }

    let (seq, empty_delta) = match target {
        TickAttributionTarget::ThisTicksDelta { seq } => (*seq, None),
        TickAttributionTarget::AnEmptyDelta {
            next_seq,
            base_commit,
        } if !base_commit.is_empty() => (
            *next_seq,
            Some(ActivityDelta {
                seq: *next_seq,
                prev_seq: next_seq.saturating_sub(1),
                base_commit: base_commit.clone(),
                patch: Vec::new(),
                scoped_paths: Vec::new(),
            }),
        ),
        // A delta whose base is unknown is worse than no delta, exactly as [`tick_delta`] says: the
        // client compares `base_commit` against its own HEAD, an empty string matches nothing, and
        // it would reconcile against a patch claiming nothing changed forever. The records still go
        // out, carrying the honest "no tick has covered it yet".
        TickAttributionTarget::AnEmptyDelta { .. } => {
            warn!(
                "session_room: {} calls are unattributed: the checkout's HEAD could not be read, so \
                 an empty delta could not name the commit it applies onto",
                broadcast.len()
            );
            (0, None)
        }
        TickAttributionTarget::NoCheckout => (0, None),
    };

    for record in &mut broadcast {
        record.activity_seq = seq;
    }
    TickActivity {
        broadcast,
        empty_delta,
    }
}
