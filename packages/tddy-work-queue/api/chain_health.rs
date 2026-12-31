//! The chain health of a work item (`#workqueue` 12/14), as it is read.

/// One leaked commit and the ancestor it belongs to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Leak {
    pub sha: String,
    /// The nearest line ancestor's branch whose PR carries it.
    pub ancestor: String,
}

/// The line edge into an item.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineState {
    /// The item contains its parent's tip.
    Linear,
    /// The parent has `by` commits the item lacks.
    Behind { by: u32 },
    /// Behind, and GitHub reports the item's PR as not mergeable.
    Conflicting { by: u32 },
    /// No reading: the parent merged or planned, or the count unreadable.
    Unknown,
}

/// One item's verdicts. `line` is `None` for an item that owns no open PR.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemChainHealth {
    pub item_id: String,
    pub leaks: Vec<Leak>,
    pub line: Option<LineState>,
}
