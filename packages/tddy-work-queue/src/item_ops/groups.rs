//! Work item groups (`#pr-groups` 1/5): a group item holds ordered stacks of member items (each
//! bottom first, with GitHub's stack number when the stack is registered) followed by free members.
//! Pure operations on a queue; the tools and the daemon call them under the queue's record lock.
//!
//! The invariants every operation keeps:
//!
//! - an item is a member of **at most one** group, and its `member_of` names that group;
//! - a group is never a member, and owns no PR and no branch of its own;
//! - a member id appears **once** across the group's stacks and free list.
//!
//! Adopting a PR that no item holds yet needs GitHub, so it is the caller's: [`member_for_pull`]
//! says which item already holds a PR, and the caller adopts the rest (`adopt_pr_as_work_item`)
//! before adding them here.

use tddy_core::changeset::WorkQueue;

pub use tddy_core::changeset::GroupStack;

/// Why a group operation was refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GroupError {
    NoSuchItem(String),
    /// The item named as a group is not one.
    NotAGroup(String),
    /// A group cannot be a member of a group.
    GroupCannotBeAMember(String),
    /// The item is already a member of a group (this one or another).
    AlreadyAMember {
        item_id: String,
        group_id: String,
    },
    /// The item is not a member of the named group.
    NotAMember {
        item_id: String,
        group_id: String,
    },
    /// An item that holds a pull request (or is already a group) cannot become a group.
    CannotBecomeAGroup {
        item_id: String,
        reason: String,
    },
    /// The placement names a stack the group does not have.
    NoSuchStack {
        group_id: String,
        index: usize,
    },
}

impl std::fmt::Display for GroupError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NoSuchItem(item) => write!(f, "item '{item}' not found"),
            Self::NotAGroup(item) => write!(f, "item '{item}' is not a group"),
            Self::GroupCannotBeAMember(item) => {
                write!(
                    f,
                    "item '{item}' is a group, and a group cannot be a member"
                )
            }
            Self::AlreadyAMember { item_id, group_id } => write!(
                f,
                "item '{item_id}' is already a member of group '{group_id}' — remove it there first"
            ),
            Self::NotAMember { item_id, group_id } => {
                write!(f, "item '{item_id}' is not a member of group '{group_id}'")
            }
            Self::CannotBecomeAGroup { item_id, reason } => {
                write!(f, "item '{item_id}' cannot become a group: {reason}")
            }
            Self::NoSuchStack { group_id, index } => {
                write!(f, "group '{group_id}' has no stack {index}")
            }
        }
    }
}

impl std::error::Error for GroupError {}

/// Where a member goes in its group. `position` is the 0-based index in the stack (bottom = 0) or
/// in the free list; `None` appends.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MemberPlacement {
    Free {
        position: Option<usize>,
    },
    Stack {
        index: usize,
        position: Option<usize>,
    },
    /// A new stack appended after the group's last one, with GitHub's number when it is registered.
    NewStack {
        number: Option<u64>,
    },
}

/// Create an empty group item titled `title`, appended to the reading order; returns its id.
pub fn create_group(queue: &mut WorkQueue, title: &str, description: &str) -> String {
    let _ = (queue, title, description);
    // TODO(group-model): implement
    unimplemented!("create_group")
}

/// Turn the existing item `item_id` into an empty group. It keeps its title, description, sessions,
/// labels, badges and files. Refused for an item that holds a PR, records a branch, is already a
/// group, or is a member of one.
pub fn make_group(queue: &mut WorkQueue, item_id: &str) -> Result<(), GroupError> {
    let _ = (queue, item_id);
    // TODO(group-model): implement
    unimplemented!("make_group")
}

/// Add `item_id` to `group_id` at `placement`, and record `member_of` on it.
pub fn add_member(
    queue: &mut WorkQueue,
    group_id: &str,
    item_id: &str,
    placement: MemberPlacement,
) -> Result<(), GroupError> {
    let _ = (queue, group_id, item_id, placement);
    // TODO(group-model): implement
    unimplemented!("add_member")
}

/// Detach `item_id` from `group_id`: it leaves the group's stacks or free list and its `member_of`
/// is cleared. The item stays in the queue.
pub fn remove_member(
    queue: &mut WorkQueue,
    group_id: &str,
    item_id: &str,
) -> Result<(), GroupError> {
    let _ = (queue, group_id, item_id);
    // TODO(group-model): implement
    unimplemented!("remove_member")
}

/// Move `item_id`, already a member of `group_id`, to `placement` (within its stack or the free
/// list, or between them). It occurs once afterwards.
pub fn move_member(
    queue: &mut WorkQueue,
    group_id: &str,
    item_id: &str,
    placement: MemberPlacement,
) -> Result<(), GroupError> {
    let _ = (queue, group_id, item_id, placement);
    // TODO(group-model): implement
    unimplemented!("move_member")
}

/// The group's member ids in reading order: each stack bottom first, in stack order, then the free
/// members.
pub fn members_in_order(queue: &WorkQueue, group_id: &str) -> Result<Vec<String>, GroupError> {
    let _ = (queue, group_id);
    // TODO(group-model): implement
    unimplemented!("members_in_order")
}

/// The item that already holds pull request `pull_number` — by its assigned PR, else by its branch
/// being the PR's `head_branch` — when one does. Groups never match.
pub fn member_for_pull(queue: &WorkQueue, pull_number: u64, head_branch: &str) -> Option<String> {
    let _ = (queue, pull_number, head_branch);
    // TODO(group-model): implement
    unimplemented!("member_for_pull")
}

/// Keep the groups whole when `item_id` is about to be deleted: a deleted group detaches all its
/// members; a deleted member leaves its group. Called by `delete_work_item` before it removes the
/// node.
pub fn forget_item(queue: &mut WorkQueue, item_id: &str) {
    let _ = (queue, item_id);
    // TODO(group-model): implement
    unimplemented!("forget_item")
}
