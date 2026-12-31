//! The names a mirror and the daemon it mirrors both use.

use tddy_service_interface::proto::activity::DeltaScope;

/// Where a fetched WIP ref lands locally. Under `refs/tddy/` rather than `refs/heads/` for the
/// reason the daemon publishes it there: it is not a branch, must never appear in `git branch`, and
/// is nothing the reader of this mirror should have to reason about.
pub const LOCAL_WIP_REF: &str = "refs/tddy/wip";

/// The method a mirror calls to read a session's deltas.
pub const STREAM_DELTA_METHOD: &str = "StreamAgentActivityDelta";

/// Which slice of a tick the mirror asks for — the **whole tick**, not the calling record's own
/// scope.
///
/// This is forced by the mirror's apply model rather than chosen. A mirror de-duplicates by tick
/// `seq` (AC29: several calls sharing one poll window apply once), so exactly one patch per tick
/// ever reaches the working tree. Asking for [`DeltaScope::Call`] would deliver the first call of a
/// window and then silently drop every later one, because their deltas carry that same `seq` and
/// come back `AlreadyApplied`; asking for [`DeltaScope::Residual`] afterwards would be dropped the
/// same way, taking with it exactly the undeclared change that scope exists to rescue.
///
/// [`DeltaScope::Tick`] is by definition the union of every call's scope and the residual, so one
/// fetch per tick carries precisely what the mirror must write — no more, and nothing missing. The
/// narrower scopes are for a consumer that renders *what one call did*; this one reconstructs a
/// worktree.
pub const MIRROR_DELTA_SCOPE: DeltaScope = DeltaScope::Tick;

/// The ref the daemon points at each tick's WIP commit.
pub fn wip_ref(session_id: &str) -> String {
    format!("refs/tddy/session/{session_id}/wip")
}
