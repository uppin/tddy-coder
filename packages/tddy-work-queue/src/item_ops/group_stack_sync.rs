//! A group follows its registered GitHub stack (`#pr-groups` 4/5): what differs between a group
//! stack's members and GitHub's stack, and applying that difference through the membership ops of
//! [`super::groups`] — never by editing the group directly.
//!
//! Members are matched to GitHub's pull requests by the PR each member item holds (its assigned PR,
//! else its branch being the PR's head). An added PR is placed at GitHub's position; the item that
//! holds it is given by the caller, who reuses or adopts it (adoption needs GitHub). A removed PR's
//! member is detached and stays in the queue. A stack GitHub no longer has keeps its members and
//! forgets its number.

use std::collections::BTreeMap;

use tddy_core::changeset::WorkQueue;
use tddy_github::stacks::{GithubStack, StackPull};

use super::groups::GroupError;

/// What differs between a group stack and GitHub's.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct StackChange {
    /// GitHub's number for the stack.
    pub stack_number: u64,
    /// PRs on GitHub's stack that no member holds, with their 0-based position on it.
    pub added: Vec<(usize, StackPull)>,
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

/// The difference between stack `stack_index` of group `group_id` and `github` — `None` when GitHub
/// answered that the stack is gone. Refused for a group stack that has no number.
pub fn stack_change(
    queue: &WorkQueue,
    group_id: &str,
    stack_index: usize,
    github: Option<&GithubStack>,
) -> Result<StackChange, GroupError> {
    let _ = (queue, group_id, stack_index, github);
    // TODO(stack-follow): implement
    unimplemented!("stack_change")
}

/// Apply `change` to stack `stack_index` of group `group_id`: each added PR's item (from
/// `item_for_pull`, which the caller filled by reusing or adopting) joins at its position, each
/// removed PR's member is detached, the members are put in GitHub's order, and a gone stack forgets
/// its number. An added PR missing from `item_for_pull` is refused, naming it.
pub fn apply_stack_change(
    queue: &mut WorkQueue,
    group_id: &str,
    stack_index: usize,
    github: Option<&GithubStack>,
    change: &StackChange,
    item_for_pull: &BTreeMap<u64, String>,
) -> Result<(), GroupError> {
    let _ = (queue, group_id, stack_index, github, change, item_for_pull);
    // TODO(stack-follow): implement
    unimplemented!("apply_stack_change")
}

/// The one-line text a `stack-sync` badge carries for `change`, e.g. `stack #1105: +#1110 −#1103`.
pub fn stack_sync_badge_text(change: &StackChange) -> String {
    let _ = change;
    // TODO(stack-follow): implement
    unimplemented!("stack_sync_badge_text")
}

/// Every `(group id, stack index, number)` of `queue` the follower watches: the numbered stacks of
/// every group. Empty is the follower's cue to stop.
pub fn followed_stacks(queue: &WorkQueue) -> Vec<(String, usize, u64)> {
    let _ = queue;
    // TODO(stack-follow): implement
    unimplemented!("followed_stacks")
}
