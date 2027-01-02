//! The work item group tools (`#pr-groups` 1/5): create a group, add, remove and move its members,
//! and read its rolled-up status beside every member's own.
//!
//! | Tool | Owner | Addressed session |
//! |---|---|---|
//! | `work_group_create` | ✓ | — |
//! | `work_group_add_member` | ✓ | — |
//! | `work_group_remove_member` | ✓ | — |
//! | `work_group_move_member` | ✓ | — |
//! | `work_group_status` | ✓ | ✓ (a read) |
//! | `work_group_sync_stack` (`#pr-groups` 4/5) | ✓ | — |
//! | `work_group_spawn_session` (`#pr-groups` 5/5) | ✓ | — |
//!
//! A member is an ordinary work item. One named by PR number reuses the item that already holds
//! that PR (or its head branch), else the PR is adopted as a new item. One named by GitHub stack
//! number brings the whole registered stack, bottom first, as a new stack of the group.
//!
//! Feature doc: docs/ft/coder/pr-stacking.md § Work item groups.

use serde_json::{json, Value};

use crate::target_host::TARGET_DAEMON_INSTANCE_ID;
use crate::tool_def::tool_def;
use crate::work_queue_tools::args::StackToolArgs;
use tddy_tool_engine_contract::ToolDef;
pub const WORK_GROUP_CREATE: &str = "work_group_create";
pub const WORK_GROUP_ADD_MEMBER: &str = "work_group_add_member";
pub const WORK_GROUP_REMOVE_MEMBER: &str = "work_group_remove_member";
pub const WORK_GROUP_MOVE_MEMBER: &str = "work_group_move_member";
pub const WORK_GROUP_STATUS: &str = "work_group_status";
/// `#pr-groups` 4/5.
pub const WORK_GROUP_SYNC_STACK: &str = "work_group_sync_stack";
/// `#pr-groups` 5/5.
pub const WORK_GROUP_SPAWN_SESSION: &str = "work_group_spawn_session";

/// The group tools, in the order they are advertised.
pub const WORK_GROUP_TOOL_NAMES: [&str; 7] = [
    WORK_GROUP_CREATE,
    WORK_GROUP_ADD_MEMBER,
    WORK_GROUP_REMOVE_MEMBER,
    WORK_GROUP_MOVE_MEMBER,
    WORK_GROUP_STATUS,
    WORK_GROUP_SYNC_STACK,
    WORK_GROUP_SPAWN_SESSION,
];

/// Whether `name` is one of the group tools.
pub fn is_work_group_tool(name: &str) -> bool {
    WORK_GROUP_TOOL_NAMES.contains(&name)
}

/// Whether `name` is a group tool a session the queue merely addresses may call: the read.
pub fn is_work_group_read_tool(name: &str) -> bool {
    name == WORK_GROUP_STATUS
}

/// What a new member is named by.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MemberSource {
    /// An item already in the queue.
    Item(String),
    /// A pull request: the item holding it, else the PR adopted as a new item.
    Pull(u64),
    /// A registered GitHub stack: all of its PRs, bottom first, as a new stack of the group.
    Stack(u64),
}

/// Where in the group a member goes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GroupSlot {
    Free,
    /// The group's stack at this 0-based index.
    Stack(usize),
    /// A new, unregistered stack appended after the group's last one.
    NewStack,
}

/// One group operation, its arguments parsed and checked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WorkGroupOp {
    /// `work_group_create`: a new group, or the PR-less item `item_id` turned into one, holding one
    /// stack per `stack_numbers` entry and the `pull_numbers` as free members.
    Create {
        title: String,
        description: String,
        item_id: Option<String>,
        stack_numbers: Vec<u64>,
        pull_numbers: Vec<u64>,
    },
    /// `work_group_add_member`.
    AddMember {
        group_id: String,
        member: MemberSource,
        into: GroupSlot,
        position: Option<usize>,
    },
    /// `work_group_remove_member`: detach; the item stays in the queue.
    RemoveMember { group_id: String, item_id: String },
    /// `work_group_move_member`.
    MoveMember {
        group_id: String,
        item_id: String,
        into: GroupSlot,
        position: Option<usize>,
    },
    /// `work_group_status`: the roll-up and each member's status, in group order.
    Status { group_id: String },
    /// `work_group_sync_stack` (`#pr-groups` 4/5): re-read the group's registered stacks from
    /// GitHub now and apply what changed, as the stack follower does on its own.
    SyncStack { group_id: String },
    /// `work_group_spawn_session` (`#pr-groups` 5/5): start the group's one session on its first
    /// unmerged member's branch and record it as the group's session. `session_type` and `model`
    /// default to the caller's own, as `work_item_spawn_session` does.
    SpawnSession {
        group_id: String,
        session_type: Option<String>,
        model: Option<String>,
        prompt: Option<String>,
    },
}

/// The group operation `tool_name` asks for, its arguments checked: `work_group_add_member` takes
/// exactly one of `item_id`, `pull_number` and `stack_number`; `into` is `"free"` (the default),
/// `"new_stack"` or a stack index; `work_group_create` takes `title` unless it names `item_id`.
pub(crate) fn work_group_op_of(
    tool_name: &str,
    args: &StackToolArgs,
) -> Result<WorkGroupOp, String> {
    let exactly_one = |tool_name: &str| {
        format!("{tool_name}: name exactly one of item_id, pull_number and stack_number")
    };
    match tool_name {
        WORK_GROUP_CREATE => {
            let title = match (&args.item_id, &args.title) {
                (Some(_), _) => String::new(),
                (None, Some(title)) => title.clone(),
                (None, None) => {
                    return Err(format!(
                        "{tool_name}: a new group needs a title — name item_id to turn an \
                         existing item into the group instead of naming a title"
                    ))
                }
            };
            Ok(WorkGroupOp::Create {
                title,
                description: args.description.clone().unwrap_or_default(),
                item_id: args.item_id.clone(),
                stack_numbers: args.stack_numbers.clone(),
                pull_numbers: args.pull_numbers.clone(),
            })
        }
        WORK_GROUP_ADD_MEMBER => {
            let member = member_source_of(tool_name, args, &exactly_one)?;
            Ok(WorkGroupOp::AddMember {
                group_id: required(tool_name, args.group_id.clone(), "group_id")?,
                member,
                into: slot_of(tool_name, args.into.as_ref())?.unwrap_or(GroupSlot::Free),
                position: args.position,
            })
        }
        WORK_GROUP_REMOVE_MEMBER => Ok(WorkGroupOp::RemoveMember {
            group_id: required(tool_name, args.group_id.clone(), "group_id")?,
            item_id: required(tool_name, args.item_id.clone(), "item_id")?,
        }),
        WORK_GROUP_MOVE_MEMBER => Ok(WorkGroupOp::MoveMember {
            group_id: required(tool_name, args.group_id.clone(), "group_id")?,
            item_id: required(tool_name, args.item_id.clone(), "item_id")?,
            into: slot_of(tool_name, args.into.as_ref())?.ok_or_else(|| {
                format!("{tool_name}: into is \"free\", \"new_stack\" or a stack index")
            })?,
            position: args.position,
        }),
        WORK_GROUP_STATUS => Ok(WorkGroupOp::Status {
            group_id: required(tool_name, args.group_id.clone(), "group_id")?,
        }),
        WORK_GROUP_SYNC_STACK => Ok(WorkGroupOp::SyncStack {
            group_id: required(tool_name, args.group_id.clone(), "group_id")?,
        }),
        WORK_GROUP_SPAWN_SESSION => Ok(WorkGroupOp::SpawnSession {
            group_id: required(tool_name, args.group_id.clone(), "group_id")?,
            session_type: args.session_type.clone(),
            model: args.model.clone(),
            prompt: args.prompt.clone(),
        }),
        other => Err(format!("{other} is not a work item group tool")),
    }
}

/// `value`, or the refusal naming the argument `tool_name` requires.
fn required<T>(tool_name: &str, value: Option<T>, argument: &str) -> Result<T, String> {
    value.ok_or_else(|| format!("{tool_name}: invalid arguments: missing field `{argument}`"))
}

/// What a member is named by: exactly one of `item_id`, `pull_number` and `stack_number`.
fn member_source_of(
    tool_name: &str,
    args: &StackToolArgs,
    exactly_one: &impl Fn(&str) -> String,
) -> Result<MemberSource, String> {
    let named = [
        args.item_id.is_some(),
        args.pull_number.is_some(),
        args.stack_number.is_some(),
    ];
    if named.into_iter().filter(|named| *named).count() != 1 {
        return Err(exactly_one(tool_name));
    }
    if let Some(item_id) = &args.item_id {
        return Ok(MemberSource::Item(item_id.clone()));
    }
    if let Some(pull_number) = args.pull_number {
        return Ok(MemberSource::Pull(pull_number));
    }
    Ok(MemberSource::Stack(
        args.stack_number.expect("exactly one source is named"),
    ))
}

/// The slot `into` names: `"free"`, `"new_stack"` or a stack index; `None` when the tool named
/// none (only `work_group_add_member` takes that, as the free list).
fn slot_of(tool_name: &str, into: Option<&serde_json::Value>) -> Result<Option<GroupSlot>, String> {
    let Some(value) = into else {
        return Ok(None);
    };
    match value {
        serde_json::Value::String(word) if word == "free" => Ok(Some(GroupSlot::Free)),
        serde_json::Value::String(word) if word == "new_stack" => Ok(Some(GroupSlot::NewStack)),
        serde_json::Value::Number(number) => {
            let index = number.as_u64().ok_or_else(|| {
                format!("{tool_name}: into is \"free\", \"new_stack\" or a stack index")
            })?;
            usize::try_from(index)
                .ok()
                .map(|index| Some(GroupSlot::Stack(index)))
                .ok_or_else(|| {
                    format!("{tool_name}: into is \"free\", \"new_stack\" or a stack index")
                })
        }
        _ => Err(format!(
            "{tool_name}: into is \"free\", \"new_stack\" or a stack index"
        )),
    }
}

/// The group tools' definitions. Every one takes the optional queue and host.
pub fn work_group_tool_defs() -> Vec<ToolDef> {
    let schema = |extra: Value, required: &[&str]| {
        let mut properties = json!({
            TARGET_DAEMON_INSTANCE_ID: {
                "type": "string",
                "description": "The host that holds the queue, as work_queue_list reports it; empty for this host."
            },
            "queue_id": {
                "type": "string",
                "description": "The work queue — the id of the session that owns it. The calling session's own queue when omitted."
            },
        });
        for (key, value) in extra.as_object().into_iter().flatten() {
            properties[key] = value.clone();
        }
        json!({ "type": "object", "properties": properties, "required": required })
    };
    let group_id = json!({ "type": "string", "description": "The group item (id as work_queue_status lists it)." });
    let item_id = json!({ "type": "string", "description": "A work item of the queue." });
    let into = json!({
        "description": "Where the member goes: \"free\" (default), \"new_stack\" (a new stack after the group's last), or the 0-based index of one of the group's stacks.",
        "oneOf": [ { "type": "string", "enum": ["free", "new_stack"] }, { "type": "integer", "minimum": 0 } ]
    });
    let position = json!({ "type": "integer", "minimum": 0, "description": "0-based position in that stack (bottom = 0) or in the free list; appended when omitted." });
    vec![
        tool_def(
            WORK_GROUP_CREATE,
            "Create a work item group: one item over one or more GitHub stacks plus free PRs, each member an ordinary work item. Name item_id to turn an existing item without a PR into the group (it keeps its title, sessions and files). stack_numbers adds each registered GitHub stack bottom first; pull_numbers adds free members. A PR already held by an item reuses that item; any other is adopted.",
            schema(
                json!({
                    "title": { "type": "string", "description": "The group's title (not needed with item_id)." },
                    "description": { "type": "string" },
                    "item_id": item_id.clone(),
                    "stack_numbers": { "type": "array", "items": { "type": "integer", "minimum": 1 }, "description": "Registered GitHub stack numbers (gh stack link)." },
                    "pull_numbers": { "type": "array", "items": { "type": "integer", "minimum": 1 }, "description": "Pull requests to add as free members." }
                }),
                &[],
            ),
        ),
        tool_def(
            WORK_GROUP_ADD_MEMBER,
            "Add a member to a group, named by exactly one of item_id, pull_number or stack_number (a whole registered GitHub stack, as a new stack of the group). An item already in a group is refused; a group cannot be a member.",
            schema(
                json!({
                    "group_id": group_id.clone(),
                    "item_id": item_id.clone(),
                    "pull_number": { "type": "integer", "minimum": 1 },
                    "stack_number": { "type": "integer", "minimum": 1 },
                    "into": into.clone(),
                    "position": position.clone()
                }),
                &["group_id"],
            ),
        ),
        tool_def(
            WORK_GROUP_REMOVE_MEMBER,
            "Detach a member from its group. The item stays in the queue as a plain item.",
            schema(json!({ "group_id": group_id.clone(), "item_id": item_id.clone() }), &["group_id", "item_id"]),
        ),
        tool_def(
            WORK_GROUP_MOVE_MEMBER,
            "Move a member within its stack or the free list, or between them.",
            schema(
                json!({ "group_id": group_id.clone(), "item_id": item_id, "into": into, "position": position }),
                &["group_id", "item_id", "into"],
            ),
        ),
        tool_def(
            WORK_GROUP_STATUS,
            "A group's rolled-up status (phase, member counts, checks summed over the members, members needing attention) and each member's own status, in group order: each stack bottom first, then the free members.",
            schema(json!({ "group_id": group_id.clone() }), &["group_id"]),
        ),
        tool_def(
            WORK_GROUP_SYNC_STACK,
            "Re-read a group's registered GitHub stacks now and apply what changed: PRs added upstream join at their position (an item already holding one is reused), removed ones are detached and stay in the queue, the order follows GitHub's. The daemon does this on its own while it follows the stacks; this makes it happen immediately. Answers each stack's change.",
            schema(json!({ "group_id": group_id }), &["group_id"]),
        ),
        tool_def(
            WORK_GROUP_SPAWN_SESSION,
            "Start one session for a group, whose scope is all of its PRs (a sweep, a cascade rebase, a fixer). It starts on the first unmerged member's branch, reusing that member's worktree, and is recorded as the group's session; members keep their own sessions. That session asks for any other member's worktree with work_group_member_worktree. session_type and model default to yours. Refused for a group with a live session or no unmerged member, and while a live member session holds the first member's worktree.",
            schema(
                json!({
                    "group_id": { "type": "string", "description": "The group item." },
                    "session_type": { "type": "string", "description": "The agent harness (e.g. claude-cli); yours when omitted." },
                    "model": { "type": "string", "description": "The model, of the harness's own family; yours when omitted." },
                    "prompt": { "type": "string", "description": "What the session is to do, added to the group brief." }
                }),
                &["group_id"],
            ),
        ),
    ]
}

#[cfg(test)]
mod tests;
