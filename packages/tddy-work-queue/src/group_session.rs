//! What a group's one session is started with (`#pr-groups` 5/5): the member it starts on and the
//! brief it reads. Pure over the queue; the daemon's spawn leg starts the session from them.

use tddy_changeset_api::api::changeset::{WorkItem, WorkQueue};

use crate::item_ops::groups::members_in_order;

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

/// The member's phase: its PR status's, else `planned` while the PR does not exist yet.
fn phase_of(member: &WorkItem) -> &str {
    member
        .pr_status
        .as_ref()
        .map(|status| status.phase.as_str())
        .unwrap_or("planned")
}

/// Whether nothing is left to work on for `member`: its PR has merged or closed.
fn settled(member: &WorkItem) -> bool {
    matches!(phase_of(member), "merged" | "closed")
}

/// The branch to work the member on: its own, else its PR's head branch.
fn branch_of(member: &WorkItem) -> Option<String> {
    member
        .branch
        .clone()
        .or_else(|| member.pr.as_ref().map(|pr| pr.head_branch.clone()))
}

/// The member the group's session starts on: the first one, in group order, that is not merged
/// and has a branch. `None` when every member has merged (or none has a branch yet).
pub fn first_unmerged_member(queue: &WorkQueue, group_id: &str) -> Option<String> {
    members_in_order(queue, group_id)
        .ok()?
        .into_iter()
        .find(|item_id| {
            queue
                .node(item_id)
                .is_some_and(|member| !settled(member) && branch_of(member).is_some())
        })
}

/// The branch the member's PR is based on: its nearest unmerged parent's (walking past unmerged
/// parents that record no branch), else the trunk.
fn base_of(queue: &WorkQueue, member: &WorkItem, trunk: &str) -> String {
    member
        .parents
        .iter()
        .filter_map(|parent_id| queue.node(parent_id))
        .filter(|parent| !settled(parent))
        .find_map(branch_of)
        .unwrap_or_else(|| trunk.to_string())
}

/// The group's members as the brief lists them, in group order, bases resolved against `trunk`.
pub fn brief_members(queue: &WorkQueue, group_id: &str, trunk: &str) -> Vec<BriefMember> {
    members_in_order(queue, group_id)
        .expect("brief_members: the group must exist")
        .into_iter()
        .map(|item_id| {
            let member = queue
                .node(&item_id)
                .expect("a group member exists in the queue");
            BriefMember {
                pull_number: member.pr.as_ref().map(|pr| pr.number),
                branch: branch_of(member),
                base: base_of(queue, member, trunk),
                phase: phase_of(member).to_string(),
                item_id,
            }
        })
        .collect()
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
    members_in_order(queue, group_id)
        .map_err(|error| format!("cannot brief group '{group_id}': {error}"))?;
    let group = queue
        .node(group_id)
        .expect("members_in_order succeeded, so the item exists");
    let mut brief = String::new();
    brief.push_str(&format!("Group {}: {}\n", group.title, group.description));
    brief.push_str("\nMembers, in group order (item, PR, branch, base, phase):\n");
    for member in brief_members(queue, group_id, trunk) {
        let pr = member
            .pull_number
            .map(|number| format!("#{number}"))
            .unwrap_or_else(|| "-".to_string());
        let branch = member.branch.as_deref().unwrap_or("-");
        brief.push_str(&format!(
            "  {}  {}  branch {}  base {}  phase {}\n",
            member.item_id, pr, branch, member.base, member.phase
        ));
    }
    brief.push_str(
        "\nAsk for any member's worktree with work_group_member_worktree, and read the group \
         with work_group_status.\n",
    );
    if let Some(prompt) = prompt {
        brief.push_str(&format!("\n{prompt}\n"));
    }
    Ok(brief)
}
