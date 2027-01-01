//! Whether an item's worktree may be cleaned (`#queue-truth` 10/12).

use pretty_assertions::assert_eq;
use tddy_changeset_format::changeset::WorktreeCleanup;
use tddy_work_queue_rules::worktree_state::{cleanable, cleanup_state, WorktreeObservation};

fn seen(
    exists: bool,
    session_running: bool,
    dirty: bool,
    unpushed_commits: u32,
) -> WorktreeObservation {
    WorktreeObservation {
        exists,
        session_running,
        dirty,
        unpushed_commits,
    }
}

#[test]
fn a_worktree_with_unpushed_commits_is_not_cleanable() {
    let table = [
        (seen(false, true, true, 3), WorktreeCleanup::Removed, false),
        (seen(true, true, false, 0), WorktreeCleanup::InUse, false),
        (seen(true, false, true, 3), WorktreeCleanup::Dirty, false),
        (
            seen(true, false, false, 3),
            WorktreeCleanup::Unpushed,
            false,
        ),
        (
            seen(true, false, false, 0),
            WorktreeCleanup::CleanAndPushed,
            true,
        ),
    ];

    assert_eq!(
        table.map(|(s, _, _)| (cleanup_state(&s), cleanable(cleanup_state(&s)))),
        table.map(|(_, state, clean)| (state, clean))
    );
}
