//! Whether an item's worktree may be cleaned (`#queue-truth` 10/12).

use tddy_changeset_format::changeset::{BadgeTone, ItemWorktree, WorktreeCleanup};

use crate::item_signals::{SignalValue, SignalWrite};

/// The signal an item's worktree state is shown under.
pub const WORKTREE_STATE_KEY: &str = "worktree.state";

/// What the worktree service saw of a worktree.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct WorktreeObservation {
    pub exists: bool,
    pub session_running: bool,
    pub dirty: bool,
    pub unpushed_commits: u32,
}

/// The cleanup state of what was seen: gone → removed; a running session → in use; then dirty,
/// then unpushed; otherwise clean and pushed.
pub fn cleanup_state(seen: &WorktreeObservation) -> WorktreeCleanup {
    if !seen.exists {
        WorktreeCleanup::Removed
    } else if seen.session_running {
        WorktreeCleanup::InUse
    } else if seen.dirty {
        WorktreeCleanup::Dirty
    } else if seen.unpushed_commits > 0 {
        WorktreeCleanup::Unpushed
    } else {
        WorktreeCleanup::CleanAndPushed
    }
}

/// Whether a worktree in `state` may be removed without losing work.
pub fn cleanable(state: WorktreeCleanup) -> bool {
    state == WorktreeCleanup::CleanAndPushed
}

/// The signal write an item's worktree shows as, under [`WORKTREE_STATE_KEY`]: its size on disk and
/// its cleanup state — *21 GiB · clean and pushed*; a worktree that is gone shows no size.
pub fn worktree_signal(worktree: &ItemWorktree) -> SignalWrite {
    let (state, tone) = match worktree.cleanup {
        WorktreeCleanup::InUse => ("in use", BadgeTone::Info),
        WorktreeCleanup::Dirty => ("uncommitted changes", BadgeTone::Warning),
        WorktreeCleanup::Unpushed => ("unpushed commits", BadgeTone::Warning),
        WorktreeCleanup::CleanAndPushed => ("clean and pushed", BadgeTone::Success),
        WorktreeCleanup::Removed => ("removed", BadgeTone::Info),
    };
    let text = match (worktree.cleanup, worktree.size_bytes) {
        (WorktreeCleanup::Removed, _) | (_, None) => state.to_string(),
        (_, Some(bytes)) => format!("{} · {state}", binary_size(bytes)),
    };
    SignalWrite {
        key: WORKTREE_STATE_KEY.to_string(),
        value: Some(SignalValue { text, tone }),
    }
}

/// `bytes` in the largest binary unit that keeps it at one or more, to one decimal when it is not
/// whole: `21 GiB`, `1.5 MiB`, `512 B`.
pub fn binary_size(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KiB", "MiB", "GiB", "TiB"];
    let mut unit = 0;
    while unit + 1 < UNITS.len() && (bytes >> (10 * (unit + 1))) > 0 {
        unit += 1;
    }
    let tenths = (u128::from(bytes) * 10) >> (10 * unit);
    match (tenths / 10, tenths % 10) {
        (whole, 0) => format!("{whole} {}", UNITS[unit]),
        (whole, tenth) => format!("{whole}.{tenth} {}", UNITS[unit]),
    }
}
