//! A group follows its registered GitHub stack (`#pr-groups` 4/5): what differs between a group
//! stack's members and GitHub's stack, and applying that difference through the membership ops of
//! [`crate::groups`] — never by editing the group directly.
//!
//! Members are matched to GitHub's pull requests by the PR each member item holds (its assigned PR,
//! else its branch being the PR's head). An added PR is placed at GitHub's position; the item that
//! holds it is given by the caller, who reuses or adopts it (adoption needs GitHub). A removed PR's
//! member is detached and stays in the queue. A stack GitHub no longer has keeps its members and
//! forgets its number.

use std::collections::{BTreeMap, HashSet};

use tddy_changeset_format::changeset::{GroupStack, WorkItem, WorkQueue};

use crate::groups::{self, GroupError, MemberPlacement};

/// A GitHub stack as a group is compared with it, its pull requests bottom first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StackOnGithub {
    pub number: u64,
    pub pulls: Vec<PullOnStack>,
}

/// One pull request of a [`StackOnGithub`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PullOnStack {
    pub number: u64,
    pub head_branch: String,
}

/// What differs between a group stack and GitHub's.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct StackChange {
    /// GitHub's number for the stack.
    pub stack_number: u64,
    /// PRs on GitHub's stack that no member holds, with their 0-based position on it.
    pub added: Vec<(usize, PullOnStack)>,
    /// Members' PR numbers GitHub's stack no longer lists.
    pub removed: Vec<u64>,
    /// The members GitHub still lists are in another order there.
    pub reordered: bool,
    /// GitHub has no such stack any more (unstacked, or 404).
    pub gone: bool,
}

impl StackChange {
    /// Whether applying it would change nothing.
    pub fn is_empty(&self) -> bool {
        self.added.is_empty() && self.removed.is_empty() && !self.reordered && !self.gone
    }
}

/// The group's stack at `stack_index`, refused when `group_id` is no group or names no such stack.
fn group_stack<'q>(
    queue: &'q WorkQueue,
    group_id: &str,
    stack_index: usize,
) -> Result<&'q GroupStack, GroupError> {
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
    group
        .group
        .as_ref()
        .expect("a group item holds its group record")
        .stacks
        .get(stack_index)
        .ok_or(GroupError::NoSuchStack {
            group_id: group_id.to_string(),
            index: stack_index,
        })
}

/// The group's stack at `stack_index`, for writing.
fn group_stack_mut<'q>(
    queue: &'q mut WorkQueue,
    group_id: &str,
    stack_index: usize,
) -> Result<&'q mut GroupStack, GroupError> {
    let group = queue
        .nodes
        .iter_mut()
        .find(|node| node.node_id == group_id)
        .ok_or_else(|| GroupError::NoSuchItem(group_id.to_string()))?;
    if !group.is_group() {
        return Err(GroupError::NotAGroup(group_id.to_string()));
    }
    let record = group
        .group
        .as_mut()
        .expect("a group item holds its group record");
    record
        .stacks
        .get_mut(stack_index)
        .ok_or(GroupError::NoSuchStack {
            group_id: group_id.to_string(),
            index: stack_index,
        })
}

/// The pull request `member` holds: its assigned PR, else its branch being one of `github`'s heads.
fn held_pull_of(member: &WorkItem, github: &StackOnGithub) -> Option<u64> {
    if let Some(pr) = &member.pr {
        return Some(pr.number);
    }
    let branch = member.branch.as_deref()?;
    github
        .pulls
        .iter()
        .find(|pull| pull.head_branch == branch)
        .map(|pull| pull.number)
}

/// The difference between stack `stack_index` of group `group_id` and `github` — `None` when GitHub
/// answered that the stack is gone. Refused for a group stack that has no number: an unregistered
/// stack is not followed.
pub fn stack_change(
    queue: &WorkQueue,
    group_id: &str,
    stack_index: usize,
    github: Option<&StackOnGithub>,
) -> Result<StackChange, GroupError> {
    let stack = group_stack(queue, group_id, stack_index)?;
    let Some(number) = stack.number else {
        return Err(GroupError::NoSuchStack {
            group_id: group_id.to_string(),
            index: stack_index,
        });
    };
    let Some(github) = github else {
        return Ok(StackChange {
            stack_number: number,
            gone: true,
            ..Default::default()
        });
    };
    // Which pull each member holds, matched as `member_for_pull` matches: assigned PR, else branch.
    let holders: Vec<Option<u64>> = stack
        .members
        .iter()
        .filter_map(|id| queue.node(id))
        .map(|member| held_pull_of(member, github))
        .collect();
    let on_github: HashSet<u64> = github.pulls.iter().map(|pull| pull.number).collect();
    let added: Vec<(usize, PullOnStack)> = github
        .pulls
        .iter()
        .enumerate()
        .filter(|(_, pull)| !holders.contains(&Some(pull.number)))
        .map(|(position, pull)| (position, pull.clone()))
        .collect();
    let removed: Vec<u64> = holders
        .iter()
        .filter_map(|held| *held)
        .filter(|number| !on_github.contains(number))
        .collect();
    // The members GitHub still lists, in the group's order and in GitHub's — a difference is a reorder.
    let in_group_order: Vec<u64> = holders
        .iter()
        .filter_map(|held| *held)
        .filter(|number| on_github.contains(number))
        .collect();
    let in_github_order: Vec<u64> = github
        .pulls
        .iter()
        .map(|pull| pull.number)
        .filter(|number| holders.contains(&Some(*number)))
        .collect();
    Ok(StackChange {
        stack_number: github.number,
        added,
        removed,
        reordered: in_group_order != in_github_order,
        gone: false,
    })
}

/// Apply `change` to stack `stack_index` of group `group_id`: each added PR's item (from
/// `item_for_pull`, which the caller filled by reusing or adopting) joins at its position, each
/// removed PR's member is detached, the members are put in GitHub's order, and a gone stack forgets
/// its number. An added PR missing from `item_for_pull` is refused, naming it.
pub fn apply_stack_change(
    queue: &mut WorkQueue,
    group_id: &str,
    stack_index: usize,
    github: Option<&StackOnGithub>,
    change: &StackChange,
    item_for_pull: &BTreeMap<u64, String>,
) -> Result<(), GroupError> {
    let Some(github) = github else {
        // Gone: the members stay, the stack is no longer registered.
        group_stack_mut(queue, group_id, stack_index)?.number = None;
        return Ok(());
    };
    // Every added PR's item is resolved by the caller — one missing is refused, naming it.
    for (_, pull) in &change.added {
        if !item_for_pull.contains_key(&pull.number) {
            return Err(GroupError::NoSuchItem(format!("pull #{}", pull.number)));
        }
    }
    // The member each removed PR belongs to, matched as `stack_change` matched it.
    let stack = group_stack(queue, group_id, stack_index)?;
    let current: Vec<String> = stack.members.clone();
    let removed_members: Vec<String> = current
        .iter()
        .filter(|id| {
            queue
                .node(id)
                .and_then(|member| held_pull_of(member, github))
                .is_some_and(|held| change.removed.contains(&held))
        })
        .cloned()
        .collect();
    // GitHub's order, as member ids: a pull's holder is the member already there, or the item the
    // caller resolved for an added pull.
    let mut desired: Vec<String> = github
        .pulls
        .iter()
        .filter_map(|pull| {
            current
                .iter()
                .find(|id| {
                    queue
                        .node(id)
                        .and_then(|member| held_pull_of(member, github))
                        .is_some_and(|held| held == pull.number)
                })
                .cloned()
                .or_else(|| item_for_pull.get(&pull.number).cloned())
        })
        .collect();
    // A member GitHub's stack does not name and the change does not remove keeps its place, after
    // the ones GitHub names.
    for member in &current {
        if !desired.contains(member) && !removed_members.contains(member) {
            desired.push(member.clone());
        }
    }
    // Detach first, so the positions below are the final ones.
    for member in &removed_members {
        groups::remove_member(queue, group_id, member)?;
    }
    // One member per position, left to right: each is placed (added, or moved from later in the
    // stack) at its position, which never disturbs the ones already settled before it.
    for (position, item_id) in desired.iter().enumerate() {
        let at = group_stack(queue, group_id, stack_index)?
            .members
            .iter()
            .position(|id| id == item_id);
        match at {
            Some(at) if at == position => {}
            Some(_) => groups::move_member(
                queue,
                group_id,
                item_id,
                MemberPlacement::Stack {
                    index: stack_index,
                    position: Some(position),
                },
            )?,
            None => {
                // An item the group already holds as a free member moves onto the stack; any other
                // joins it.
                let in_this_group = queue
                    .node(item_id)
                    .and_then(|member| member.member_of.clone())
                    .as_deref()
                    == Some(group_id);
                let placement = MemberPlacement::Stack {
                    index: stack_index,
                    position: Some(position),
                };
                if in_this_group {
                    groups::move_member(queue, group_id, item_id, placement)?
                } else {
                    groups::add_member(queue, group_id, item_id, placement)?
                }
            }
        }
    }
    Ok(())
}

/// The one-line text a `stack-sync` badge carries for `change`, e.g. `stack #1105: +#1110 −#1103`.
pub fn stack_sync_badge_text(change: &StackChange) -> String {
    let mut parts: Vec<String> = change
        .added
        .iter()
        .map(|(_, pull)| format!("+#{}", pull.number))
        .collect();
    parts.extend(
        change
            .removed
            .iter()
            .map(|number| format!("\u{2212}#{number}")),
    );
    if change.reordered {
        parts.push("reordered".to_string());
    }
    if change.gone {
        parts.push("gone".to_string());
    }
    if parts.is_empty() {
        return format!("stack #{}: unchanged", change.stack_number);
    }
    format!("stack #{}: {}", change.stack_number, parts.join(" "))
}

/// Every `(group id, stack index, number)` of `queue` the follower watches: the numbered stacks of
/// every group. Empty is the follower's cue to stop.
pub fn followed_stacks(queue: &WorkQueue) -> Vec<(String, usize, u64)> {
    queue
        .nodes
        .iter()
        .filter(|node| node.is_group())
        .flat_map(|group| {
            let group_id = group.node_id.clone();
            group
                .group
                .as_ref()
                .expect("a group item holds its group record")
                .stacks
                .iter()
                .enumerate()
                .filter_map(move |(index, stack)| {
                    stack.number.map(|number| (group_id.clone(), index, number))
                })
        })
        .collect()
}
