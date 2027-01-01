//! A `QueryBranch` leg the lane refused fails the query instead of answering an empty leg the view
//! would paint as fact ("no worktree", "no remote"); a leg that failed any other way still degrades
//! alone.

use super::branch_reads::degrade_unless_refused;
use tddy_rpc::{Code, Status};
use tddy_service_interface::proto::work_queue::{BranchRemote, BranchWorktree};

fn a_full_lane() -> Status {
    Status::unavailable("QueryBranch: read the branch's worktree: too many git reads are already running; try again shortly")
}

#[test]
fn a_refused_worktree_leg_fails_the_query_instead_of_reporting_no_worktree() {
    // Given
    let refused: Result<BranchWorktree, Status> = Err(a_full_lane());

    // When
    let leg = degrade_unless_refused("worktree", refused);

    // Then
    assert_eq!(leg.map_err(|s| s.code()), Err(Code::Unavailable));
}

#[test]
fn a_refused_remote_leg_fails_the_query_instead_of_reporting_no_remote() {
    // Given
    let refused: Result<BranchRemote, Status> = Err(a_full_lane());

    // When
    let leg = degrade_unless_refused("remote", refused);

    // Then
    assert_eq!(leg.map_err(|s| s.code()), Err(Code::Unavailable));
}

#[test]
fn a_timed_out_leg_still_degrades_to_its_empty_value() {
    // Given
    let timed_out: Result<BranchRemote, Status> = Err(Status::deadline_exceeded(
        "QueryBranch: remote ref: timed out after 300s",
    ));

    // When
    let leg = degrade_unless_refused("remote", timed_out);

    // Then
    assert_eq!(leg.map_err(|s| s.code()), Ok(BranchRemote::default()));
}
