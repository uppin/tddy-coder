use crate::attach::SessionAddress;
use tddy_service_interface::proto::activity::{
    AgentActivityDeltaChunk, AgentActivityDeltaRequest, AgentActivityRecord,
};
use tddy_service_interface::proto::worktree_activity::{
    WorktreeActivityEvent, WorktreeActivityKind,
};
use tddy_session_sync_api::api::delta::{Delta, DeltaError};
use tddy_session_sync_api::api::record::{IgnoreReason, RecordDecision};
use tddy_session_sync_api::api::wire::MIRROR_DELTA_SCOPE;

/// Whether a record's tick is one the mirror still needs.
///
/// Deliberately not filtered by `tool_name`: a whitelist of editing tools is a list that goes out
/// of date, and a tool missing from it is a change that reaches the mirror never. What decides is
/// the tick — if the mirror has not applied it, it needs it, whatever ran.
pub fn decide_record(record: &AgentActivityRecord, last_seq: u64) -> RecordDecision {
    // `NO_TICK`, not the literal 0, and the two are now genuinely different facts: `#unbundle`
    // node 7 numbers a session's deltas from `FIRST_TICK` (1), so this arm means "no tick has
    // covered this call yet" and nothing else. On the coordinate before it, a first delta was also
    // numbered 0 and this arm silently discarded it.
    if record.activity_seq == tddy_service_interface::session_activity::NO_TICK {
        return RecordDecision::Ignore(IgnoreReason::NoTickYet);
    }
    if record.activity_seq <= last_seq {
        return RecordDecision::Ignore(IgnoreReason::AlreadyApplied {
            seq: record.activity_seq,
            last_seq,
        });
    }
    if record.call_id.is_empty() {
        return RecordDecision::Ignore(IgnoreReason::Unaddressable {
            seq: record.activity_seq,
        });
    }
    RecordDecision::FetchDelta {
        call_id: record.call_id.clone(),
        seq: record.activity_seq,
    }
}

/// What the syncer does about one worktree-activity event.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WorktreeDecision {
    /// The checkout's `HEAD` moved; restore from git (AC28).
    Reconcile,
    /// Nothing to do: the event carries no paths and no content, and whatever it reports is
    /// delivered as a delta by the tick that measured it.
    Ignore,
}

pub fn decide_worktree(event: &WorktreeActivityEvent) -> WorktreeDecision {
    match event.kind() {
        WorktreeActivityKind::Commit => WorktreeDecision::Reconcile,
        WorktreeActivityKind::FilesChanged | WorktreeActivityKind::Unspecified => {
            WorktreeDecision::Ignore
        }
    }
}

/// The request that fetches one tick's patch.
pub fn delta_request(
    address: &SessionAddress,
    session_token: &str,
    call_id: &str,
) -> AgentActivityDeltaRequest {
    AgentActivityDeltaRequest {
        session_token: session_token.to_string(),
        session_id: address.session_id.clone(),
        // Routed explicitly rather than left empty: the daemon in the room is the one that owns
        // the session, but saying so costs nothing and a silently mis-routed delta is a mirror
        // built from another host's worktree.
        daemon_instance_id: address.daemon_instance_id.clone(),
        call_id: call_id.to_string(),
        scope: MIRROR_DELTA_SCOPE as i32,
    }
}

/// Reassemble the frames of one `StreamAgentActivityDelta` call into the patch they carry.
pub fn reassemble(chunks: &[AgentActivityDeltaChunk]) -> Result<Delta, DeltaError> {
    let Some(first) = chunks.first() else {
        return Err(DeltaError::NoFrames);
    };

    for later in &chunks[1..] {
        for (field, first, later) in [
            ("seq", first.seq.to_string(), later.seq.to_string()),
            (
                "prev_seq",
                first.prev_seq.to_string(),
                later.prev_seq.to_string(),
            ),
            (
                "base_commit",
                first.base_commit.clone(),
                later.base_commit.clone(),
            ),
            (
                "total_byte_size",
                first.total_byte_size.to_string(),
                later.total_byte_size.to_string(),
            ),
        ] {
            if first != later {
                return Err(DeltaError::Inconsistent {
                    field,
                    first,
                    later,
                });
            }
        }
    }

    let patch: Vec<u8> = chunks
        .iter()
        .flat_map(|chunk| chunk.patch.iter().copied())
        .collect();
    if patch.len() as u64 != first.total_byte_size {
        return Err(DeltaError::Truncated {
            declared: first.total_byte_size,
            received: patch.len(),
        });
    }

    Ok(Delta {
        seq: first.seq,
        prev_seq: first.prev_seq,
        base_commit: first.base_commit.clone(),
        patch,
        scoped_paths: first.scoped_paths.clone(),
    })
}
