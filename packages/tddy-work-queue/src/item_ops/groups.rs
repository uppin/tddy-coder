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

use tddy_changeset_api::api::changeset::{WorkItem, WorkItemGroup, WorkQueue};

use super::next_free_node_id;
use super::order::{assign_missing_display_order, next_display_order};

pub use tddy_changeset_api::api::changeset::GroupStack;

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
    assign_missing_display_order(queue);
    let node_id = next_free_node_id(queue);
    let item = WorkItem {
        node_id: node_id.clone(),
        title: title.to_string(),
        description: description.to_string(),
        display_order: Some(next_display_order(queue)),
        group: Some(WorkItemGroup::default()),
        ..WorkItem::default()
    };
    queue.nodes.push(item);
    node_id
}

/// The queue position of the group item `group_id`, refused when it is unknown or not a group.
fn group_position(queue: &WorkQueue, group_id: &str) -> Result<usize, GroupError> {
    queue
        .nodes
        .iter()
        .position(|node| node.node_id == group_id)
        .ok_or_else(|| GroupError::NoSuchItem(group_id.to_string()))
        .and_then(|index| {
            queue.nodes[index]
                .is_group()
                .then_some(index)
                .ok_or_else(|| GroupError::NotAGroup(group_id.to_string()))
        })
}

/// The queue position of the item `item_id`, refused when it is unknown.
fn item_position(queue: &WorkQueue, item_id: &str) -> Result<usize, GroupError> {
    queue
        .nodes
        .iter()
        .position(|node| node.node_id == item_id)
        .ok_or_else(|| GroupError::NoSuchItem(item_id.to_string()))
}

/// Insert `item_id` into `list` at `position`; a position past the end appends.
fn insert_at(list: &mut Vec<String>, item_id: String, position: Option<usize>) {
    let at = position.unwrap_or(list.len()).min(list.len());
    list.insert(at, item_id);
}

/// Turn the existing item `item_id` into an empty group. It keeps its title, description, sessions,
/// labels, badges and files. Refused for an item that holds a PR, records a branch, is already a
/// group, or is a member of one.
pub fn make_group(queue: &mut WorkQueue, item_id: &str) -> Result<(), GroupError> {
    let node = queue
        .nodes
        .iter()
        .find(|node| node.node_id == item_id)
        .ok_or_else(|| GroupError::NoSuchItem(item_id.to_string()))?;
    if node.is_group() {
        return Err(GroupError::CannotBecomeAGroup {
            item_id: item_id.to_string(),
            reason: "it is already a group".to_string(),
        });
    }
    if let Some(group_id) = &node.member_of {
        return Err(GroupError::CannotBecomeAGroup {
            item_id: item_id.to_string(),
            reason: format!("it is a member of group '{group_id}'"),
        });
    }
    if let Some(pr) = &node.pr {
        return Err(GroupError::CannotBecomeAGroup {
            item_id: item_id.to_string(),
            reason: format!("it holds pull request #{}", pr.number),
        });
    }
    if let Some(branch) = &node.branch {
        return Err(GroupError::CannotBecomeAGroup {
            item_id: item_id.to_string(),
            reason: format!("it records the branch '{branch}'"),
        });
    }
    if let Some(node) = queue.nodes.iter_mut().find(|node| node.node_id == item_id) {
        node.group = Some(WorkItemGroup::default());
    }
    Ok(())
}

/// Add `item_id` to `group_id` at `placement`, and record `member_of` on it.
pub fn add_member(
    queue: &mut WorkQueue,
    group_id: &str,
    item_id: &str,
    placement: MemberPlacement,
) -> Result<(), GroupError> {
    let member = item_position(queue, item_id)?;
    {
        let member_node = &queue.nodes[member];
        if member_node.is_group() {
            return Err(GroupError::GroupCannotBeAMember(item_id.to_string()));
        }
        if let Some(current) = &member_node.member_of {
            return Err(GroupError::AlreadyAMember {
                item_id: item_id.to_string(),
                group_id: current.clone(),
            });
        }
    }
    let group = group_position(queue, group_id)?;
    let record = queue.nodes[group]
        .group
        .as_mut()
        .expect("a group item holds its group record");
    match &placement {
        MemberPlacement::Free { position } => {
            insert_at(&mut record.free, item_id.to_string(), *position);
        }
        MemberPlacement::Stack { index, position } => {
            let stack = record
                .stacks
                .get_mut(*index)
                .ok_or_else(|| GroupError::NoSuchStack {
                    group_id: group_id.to_string(),
                    index: *index,
                })?;
            insert_at(&mut stack.members, item_id.to_string(), *position);
        }
        MemberPlacement::NewStack { number } => record.stacks.push(GroupStack {
            number: *number,
            members: vec![item_id.to_string()],
        }),
    }
    queue.nodes[member].member_of = Some(group_id.to_string());
    Ok(())
}

/// Detach `item_id` from `group_id`: it leaves the group's stacks or free list and its `member_of`
/// is cleared. The item stays in the queue.
pub fn remove_member(
    queue: &mut WorkQueue,
    group_id: &str,
    item_id: &str,
) -> Result<(), GroupError> {
    let group = group_position(queue, group_id)?;
    let member = item_position(queue, item_id)?;
    let record = queue.nodes[group]
        .group
        .as_mut()
        .expect("a group item holds its group record");
    let in_stack = record.stacks.iter_mut().find_map(|stack| {
        stack
            .members
            .iter()
            .position(|candidate| candidate == item_id)
            .map(|position| (stack, position))
    });
    match in_stack {
        Some((stack, position)) => {
            stack.members.remove(position);
        }
        None => {
            let in_free = record
                .free
                .iter()
                .position(|candidate| candidate == item_id);
            let Some(position) = in_free else {
                return Err(GroupError::NotAMember {
                    item_id: item_id.to_string(),
                    group_id: group_id.to_string(),
                });
            };
            record.free.remove(position);
        }
    }
    queue.nodes[member].member_of = None;
    Ok(())
}

/// Move `item_id`, already a member of `group_id`, to `placement` (within its stack or the free
/// list, or between them). It occurs once afterwards.
pub fn move_member(
    queue: &mut WorkQueue,
    group_id: &str,
    item_id: &str,
    placement: MemberPlacement,
) -> Result<(), GroupError> {
    let group = group_position(queue, group_id)?;
    item_position(queue, item_id)?;
    if let MemberPlacement::Stack { index, .. } = &placement {
        let stacks = &queue.nodes[group]
            .group
            .as_ref()
            .expect("a group item holds its group record")
            .stacks;
        if *index >= stacks.len() {
            return Err(GroupError::NoSuchStack {
                group_id: group_id.to_string(),
                index: *index,
            });
        }
    }
    let record = queue.nodes[group]
        .group
        .as_mut()
        .expect("a group item holds its group record");
    let current = record.stacks.iter_mut().find_map(|stack| {
        stack
            .members
            .iter()
            .position(|candidate| candidate == item_id)
            .map(|position| (stack, position))
    });
    match current {
        Some((stack, position)) => {
            stack.members.remove(position);
        }
        None => {
            let in_free = record
                .free
                .iter()
                .position(|candidate| candidate == item_id)
                .ok_or_else(|| GroupError::NotAMember {
                    item_id: item_id.to_string(),
                    group_id: group_id.to_string(),
                })?;
            record.free.remove(in_free);
        }
    }
    let record = queue.nodes[group]
        .group
        .as_mut()
        .expect("a group item holds its group record");
    match &placement {
        MemberPlacement::Free { position } => {
            insert_at(&mut record.free, item_id.to_string(), *position);
        }
        MemberPlacement::Stack { index, position } => {
            let stack = &mut record.stacks[*index];
            insert_at(&mut stack.members, item_id.to_string(), *position);
        }
        MemberPlacement::NewStack { number } => record.stacks.push(GroupStack {
            number: *number,
            members: vec![item_id.to_string()],
        }),
    }
    Ok(())
}

/// The group's member ids in reading order: each stack bottom first, in stack order, then the free
/// members.
pub fn members_in_order(queue: &WorkQueue, group_id: &str) -> Result<Vec<String>, GroupError> {
    let group = queue
        .node(group_id)
        .filter(|node| node.is_group())
        .ok_or_else(|| {
            if queue.node(group_id).is_some() {
                GroupError::NotAGroup(group_id.to_string())
            } else {
                GroupError::NoSuchItem(group_id.to_string())
            }
        })?;
    Ok(group
        .group
        .as_ref()
        .map(|record| {
            record
                .stacks
                .iter()
                .flat_map(|stack| stack.members.iter().cloned())
                .chain(record.free.iter().cloned())
                .collect()
        })
        .unwrap_or_default())
}

/// The item that already holds pull request `pull_number` — by its assigned PR, else by its branch
/// being the PR's `head_branch` — when one does. Groups never match.
pub fn member_for_pull(queue: &WorkQueue, pull_number: u64, head_branch: &str) -> Option<String> {
    queue
        .nodes
        .iter()
        .filter(|node| !node.is_group())
        .find(|node| {
            node.pr.as_ref().is_some_and(|pr| pr.number == pull_number)
                || node.branch.as_deref() == Some(head_branch)
        })
        .map(|node| node.node_id.clone())
}

/// Keep the groups whole when `item_id` is about to be deleted: a deleted group detaches all its
/// members; a deleted member leaves its group. Called by `delete_work_item` before it removes the
/// node.
pub fn forget_item(queue: &mut WorkQueue, item_id: &str) {
    let deleting_a_group = queue.node(item_id).is_some_and(|node| node.is_group());
    if deleting_a_group {
        for node in &mut queue.nodes {
            if node.member_of.as_deref() == Some(item_id) {
                node.member_of = None;
            }
        }
        return;
    }
    let Some(group_id) = queue.node(item_id).and_then(|node| node.member_of.clone()) else {
        return;
    };
    if let Some(group) = queue
        .nodes
        .iter_mut()
        .find(|node| node.node_id == group_id && node.is_group())
    {
        if let Some(record) = group.group.as_mut() {
            for stack in &mut record.stacks {
                stack.members.retain(|member| member != item_id);
            }
            record.free.retain(|member| member != item_id);
        }
    }
}
