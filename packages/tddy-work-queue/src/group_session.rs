//! What a group's one session is started with (`#pr-groups` 5/5): the member it starts on and the
//! brief it reads. Pure over the queue; the daemon's spawn leg starts the session from them.

use tddy_core::changeset::WorkQueue;

/// One member as the brief lists it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BriefMember {
    pub item_id: String,
    pub pull_number: Option<u64>,
    pub branch: Option<String>,
    /// The branch the member's PR is based on — its nearest unmerged parent's, else the trunk.
    pub base: String,
    /// `planned`, `open`, `merged` or `closed`.
    pub phase: String,
}

/// The member the group's session starts on: the first one, in group order, that is not merged
/// and has a branch. `None` when every member has merged (or none has a branch yet).
pub fn first_unmerged_member(queue: &WorkQueue, group_id: &str) -> Option<String> {
    let _ = (queue, group_id);
    // TODO(group-session): implement
    unimplemented!("first_unmerged_member")
}

/// The group's members as the brief lists them, in group order, bases resolved against `trunk`.
pub fn brief_members(queue: &WorkQueue, group_id: &str, trunk: &str) -> Vec<BriefMember> {
    let _ = (queue, group_id, trunk);
    // TODO(group-session): implement
    unimplemented!("brief_members")
}

/// The initial prompt of the group's session: the group's title and description, a table of its
/// members (item, PR, branch, base, phase) in group order, how to get a member's worktree
/// (`work_group_member_worktree`) and read the group (`work_group_status`), then `prompt` when given.
pub fn group_session_brief(
    queue: &WorkQueue,
    group_id: &str,
    trunk: &str,
    prompt: Option<&str>,
) -> Result<String, String> {
    let _ = (queue, group_id, trunk, prompt);
    // TODO(group-session): implement
    unimplemented!("group_session_brief")
}
