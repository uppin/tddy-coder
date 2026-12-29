//! The per-session delta ring's port: what `StreamAgentActivityDelta` answers from, and the
//! values a lookup carries.
//!
//! The ring itself lives in the session room of `tddy-daemon-livekit`; that crate's ring
//! implements this port. What this interface owns is the authorization order, the four
//! refusals and the framing — the ring is a measurement of a live checkout that only the
//! host hosting that room ever took.

use tddy_rpc::Status;

/// Which slice of a tick's diff a delta lookup asks for.
///
/// The session room's ring implements the port this scope parameterises, so the vocabulary
/// lives here with the port rather than with the room: a caller asks for one of the three
/// slices without naming the crate that measured them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeltaScope {
    /// The paths the named call is credited with — the default.
    Call,
    /// The paths of that tick claimed by no call.
    Residual,
    /// The whole tick, unscoped.
    Tick,
}

/// One tick's measured change, as the session room that took it describes it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MeasuredDelta {
    /// The tick this patch belongs to — `FIRST_TICK` or later, never `NO_TICK`.
    pub seq: u64,
    /// The tick this one follows.
    pub prev_seq: u64,
    /// The commit the patch applies onto.
    pub base_commit: String,
    /// `git diff --binary` output, limited to `scoped_paths`.
    pub patch: Vec<u8>,
    /// The paths the patch is limited to — the request's scope, resolved.
    pub scoped_paths: Vec<String>,
}

/// What a delta lookup found. Total rather than a `Result<Option<_>, _>`, so the four answers a
/// caller has to tell apart each name themselves at the call site.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DeltaLookup {
    /// The delta, scoped as asked.
    Found(MeasuredDelta),
    /// No session room for this session is hosted on this host, so it has no deltas and never
    /// will. An absence, not a failure.
    NoRoomHere,
    /// This host has no record of that call in this session.
    UnknownCall,
    /// The call is known and its delta has aged out of the session's ring.
    AgedOut { seq: u64 },
}

/// The per-session ring of measured deltas `StreamAgentActivityDelta` answers from.
///
/// A port rather than a lookup the activity service performs: the ring is filled by the
/// session room's poll loop in `tddy-daemon-livekit`, and a patch is a measurement of a
/// live checkout that only the host hosting that room ever took. What the activity service
/// owns is the authorization order, the four refusals and the framing.
pub trait SessionDeltaStores: Send + Sync {
    /// What the ring holds for `call_id`, or why it could not be read at all.
    ///
    /// The `Err` is not a fifth absence: it is "this host could not answer the question", which a
    /// client retries, where all four [`DeltaLookup`] answers are settled facts it acts on.
    fn delta_for_call(
        &self,
        session_id: &str,
        call_id: &str,
        scope: DeltaScope,
    ) -> Result<DeltaLookup, Status>;
}
