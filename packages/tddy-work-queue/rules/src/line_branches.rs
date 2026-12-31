//! The queue's items that own a branch, each with its line parent: what commit analysis reads.

use crate::lineage::LineEndpoint;

/// An item resolved for commit analysis: its branch and its line parent (n9's lineage).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemBranch {
    pub item_id: String,
    pub branch: String,
    pub line_parent: LineEndpoint,
}

/// The queue's items that own a branch, each with its line parent. An item whose line edge is unknown
/// (cyclic or dangling planned parents) is left out.
pub fn item_branches(
    queue: &tddy_changeset_format::changeset::WorkQueue,
    line: &[(String, LineEndpoint)],
) -> Vec<ItemBranch> {
    queue
        .nodes
        .iter()
        .filter_map(|item| {
            let branch = item.branch.clone()?;
            let (_, line_parent) = line.iter().find(|(id, _)| *id == item.node_id)?;
            Some(ItemBranch {
                item_id: item.node_id.clone(),
                branch,
                line_parent: line_parent.clone(),
            })
        })
        .collect()
}
