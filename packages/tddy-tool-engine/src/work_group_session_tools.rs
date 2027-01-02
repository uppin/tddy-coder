//! The tool a group's own session is offered (`#pr-groups` 5/5): a worktree for any member of its
//! group, created on demand.
//!
//! Offered to **one** session per group — the one the group item records as its `session_id` —
//! never by queue access: the owner works through the members' own sessions, and a member's session
//! has no business opening its siblings. Served only for that group's members.
//!
//! Feature doc: docs/ft/coder/pr-stacking.md § Work item groups.

use serde_json::json;
use tddy_changeset_format::changeset::{WorkItem, WorkQueue};

use tddy_tool_engine_contract::ToolDef;
use tddy_tool_engine_session_tools::target_host::TARGET_DAEMON_INSTANCE_ID;
use tddy_tool_engine_session_tools::tool_def::tool_def;

pub const WORK_GROUP_MEMBER_WORKTREE: &str = "work_group_member_worktree";

/// The group-session tools, in the order they are advertised.
pub const WORK_GROUP_SESSION_TOOL_NAMES: [&str; 1] = [WORK_GROUP_MEMBER_WORKTREE];

/// Whether `name` is a group-session tool.
pub fn is_work_group_session_tool(name: &str) -> bool {
    WORK_GROUP_SESSION_TOOL_NAMES.contains(&name)
}

/// Whether nothing is left to work on for `member`: its PR has merged or closed.
fn settled(member: &WorkItem) -> bool {
    matches!(
        member
            .pr_status
            .as_ref()
            .map(|status| status.phase.as_str())
            .unwrap_or("planned"),
        "merged" | "closed"
    )
}

/// The branch to work the member on: its own, else its PR's head branch.
fn branch_of(member: &WorkItem) -> Option<String> {
    member
        .branch
        .clone()
        .or_else(|| member.pr.as_ref().map(|pr| pr.head_branch.clone()))
}

/// The groups of `queue` whose session `caller` is, in queue order.
pub fn groups_led_by(queue: &WorkQueue, caller: &str) -> Vec<String> {
    queue
        .nodes
        .iter()
        .filter(|node| node.is_group() && node.session_id.as_deref() == Some(caller))
        .map(|node| node.node_id.clone())
        .collect()
}

/// The group-session tools `caller` is offered on `queue`: all of them when it leads a group, none
/// otherwise.
pub fn work_group_session_tools_offered_to(queue: &WorkQueue, caller: &str) -> Vec<ToolDef> {
    if groups_led_by(queue, caller).is_empty() {
        Vec::new()
    } else {
        work_group_session_tool_defs()
    }
}

/// Why a member worktree was refused before any git ran.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MemberWorktreeRefusal {
    /// `caller` is not the session of group `group_id`.
    NotTheGroupSession { group_id: String },
    /// The item is not a member of the group.
    NotAMember { item_id: String, group_id: String },
    /// The member's PR has merged: there is nothing to work on.
    Merged { item_id: String },
    /// The member has no branch to put a worktree on yet.
    NoBranch { item_id: String },
}

/// Whether `caller` may open a worktree for member `item_id` of group `group_id` in `queue`; the
/// branch to open it on when it may. Holder and disk checks are the daemon's, after this.
pub fn member_worktree_branch(
    queue: &WorkQueue,
    caller: &str,
    group_id: &str,
    item_id: &str,
) -> Result<String, MemberWorktreeRefusal> {
    let is_the_group_session =
        |node: &WorkItem| node.is_group() && node.session_id.as_deref() == Some(caller);
    if !queue.node(group_id).is_some_and(is_the_group_session) {
        return Err(MemberWorktreeRefusal::NotTheGroupSession {
            group_id: group_id.to_string(),
        });
    }
    let member = queue
        .node(item_id)
        .filter(|node| node.member_of.as_deref() == Some(group_id))
        .ok_or_else(|| MemberWorktreeRefusal::NotAMember {
            item_id: item_id.to_string(),
            group_id: group_id.to_string(),
        })?;
    if settled(member) {
        return Err(MemberWorktreeRefusal::Merged {
            item_id: item_id.to_string(),
        });
    }
    branch_of(member).ok_or_else(|| MemberWorktreeRefusal::NoBranch {
        item_id: item_id.to_string(),
    })
}

/// Whether `free_bytes` of free space allow one more worktree, given the daemon's `floor`; the
/// refusal names both, in GiB.
pub fn disk_allows_a_worktree(free_bytes: u64, floor: u64) -> Result<(), String> {
    const BYTES_PER_GIB: f64 = 1024.0 * 1024.0 * 1024.0;
    if free_bytes >= floor {
        return Ok(());
    }
    Err(format!(
        "only {:.0} GiB of the host's disk is free, and a new worktree needs {:.0} GiB",
        free_bytes as f64 / BYTES_PER_GIB,
        floor as f64 / BYTES_PER_GIB
    ))
}

/// The group-session tools' definitions.
pub fn work_group_session_tool_defs() -> Vec<ToolDef> {
    vec![tool_def(
        WORK_GROUP_MEMBER_WORKTREE,
        "Get a worktree for one member of your group, on that member's branch: the member's existing worktree when its branch has one, otherwise a new one. Offered only to a group's own session, for that group's members. Refused for a merged member, a worktree a live member session holds, and when the host's free disk is under its floor.",
        json!({
            "type": "object",
            "properties": {
                "group_id": { "type": "string", "description": "Your group." },
                "item_id": { "type": "string", "description": "The member whose worktree you need." },
                "queue_id": { "type": "string", "description": "The work queue holding the group." },
                TARGET_DAEMON_INSTANCE_ID: { "type": "string", "description": "The host that holds the queue; empty for this host." }
            },
            "required": ["group_id", "item_id"]
        }),
    )]
}
