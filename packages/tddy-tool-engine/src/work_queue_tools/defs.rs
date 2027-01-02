use crate::project_home_tools::{tool_def, TARGET_DAEMON_INSTANCE_ID};
use crate::work_queue_tools::PR_ADD_PLANNED;
use crate::work_queue_tools::PR_ADOPT;
use crate::work_queue_tools::PR_COMMENTS;
use crate::work_queue_tools::PR_DELETE_PLANNED;
use crate::work_queue_tools::PR_READ;
use crate::work_queue_tools::PR_SEARCH;
use crate::work_queue_tools::PR_SET_STATUS;
use crate::work_queue_tools::PR_STACK_LIST;
use crate::work_queue_tools::PR_STACK_STATUS;
use crate::work_queue_tools::PR_UPDATE_PLANNED;
use crate::work_queue_tools::STACK_ID;
use serde_json::{json, Value};
use tddy_tool_engine_contract::ToolDef;

/// The plan and read tools' definitions, then the four link tools'. Every one takes [`TARGET_DAEMON_INSTANCE_ID`]; every one but the
/// two project-level tools takes [`STACK_ID`].
pub fn stack_tool_defs() -> Vec<ToolDef> {
    let node_id = |what: &str| json!({ "type": "string", "description": what });
    let parents = json!({
        "type": "array",
        "items": { "type": "string" },
        "description": "Parent node ids (chosen ancestors); empty for a root node."
    });
    let mut defs = vec![
        tool_def(
            PR_STACK_LIST,
            "List the PR stacks of this project on a host — this one unless daemon_instance_id names another — each with its queue_id (the id of the session that owns it), title, the host that holds it and its node count. Name a queue by its queue_id (and daemon_instance_id) in the other work_ tools.",
            object(json!({}), &[]),
        ),
        tool_def(
            PR_STACK_STATUS,
            "List every PR node in a stack with its live GitHub state and computed internal status (needs-repoint / has-conflicts / ready-to-merge / merged / up-to-date). Refreshes and persists derived statuses; agent overrides are preserved.",
            stack_object(json!({}), &[]),
        ),
        tool_def(
            PR_READ,
            "Read one pull request in full: title, body, state, base/head, mergeability, size, the latest review state per reviewer, and the head commit's check runs. Address it by exactly one of node_id (a node of queue_id) or pull_number — naming neither or both is rejected, and a node that records no PR url cannot be addressed by node_id. Pass include_files for the changed-file list, which is otherwise neither fetched nor returned.",
            stack_object(
                json!({
                    "node_id": node_id("WorkQueue node id whose PR to read; name this or pull_number, not both."),
                    "pull_number": { "type": "integer", "minimum": 1, "description": "Pull request number to read; name this or node_id, not both." },
                    "include_files": { "type": "boolean", "description": "Include the changed-file list (omitted by default)." }
                }),
                &[],
            ),
        ),
        tool_def(
            PR_SEARCH,
            "Search this project's repository's pull requests, including ones no stack tracks, by text, state (open/closed/merged/all, default open), author and base branch. The repository is always the project's own and cannot be chosen. Returns at most limit hits (default 20, hard cap 100), each with number, title, state, draft, author, url and updated_at — GitHub's search reports no head or base branch, so follow up with work_pr_read when you need them.",
            stack_object(
                json!({
                    "query": { "type": "string", "description": "Free text matched against PR titles and bodies." },
                    "state": { "type": "string", "enum": ["open", "closed", "merged", "all"], "description": "Default open." },
                    "author": { "type": "string", "description": "Restrict to PRs opened by this GitHub login." },
                    "base": { "type": "string", "description": "Restrict to PRs whose base branch is this one." },
                    "limit": { "type": "integer", "minimum": 0, "description": "Maximum hits to return (default 20, hard cap 100)." }
                }),
                &[],
            ),
        ),
        tool_def(
            PR_COMMENTS,
            "Read a pull request's review feedback as three separate sections: submitted reviews, diff-anchored comment threads in reply order, and conversation comments. Address it by exactly one of node_id (a node of queue_id) or pull_number — naming neither or both is rejected. A thread's resolved/unresolved state is not available over this API, so no thread reports one: read the replies to judge.",
            stack_object(
                json!({
                    "node_id": node_id("WorkQueue node id whose PR feedback to read; name this or pull_number, not both."),
                    "pull_number": { "type": "integer", "minimum": 1, "description": "Pull request number to read; name this or node_id, not both." }
                }),
                &[],
            ),
        ),
        tool_def(
            PR_ADD_PLANNED,
            "Add a new planned PR node to a stack, choosing its ancestors from existing node ids. Returns the server-assigned node id.",
            stack_object(
                json!({
                    "title": { "type": "string", "description": "PR title." },
                    "description": { "type": "string", "description": "PR description / body." },
                    "branch_suggestion": { "type": "string", "description": "Optional suggested branch name (feature/<stack>/<node>)." },
                    "parents": parents.clone()
                }),
                &["title", "description"],
            ),
        ),
        tool_def(
            PR_UPDATE_PLANNED,
            "Edit a stack node's title, description and/or branch_suggestion. Title and description are editable at any time, including once the node owns a branch, a child session and an open PR; branch_suggestion only while the node owns no branch. A call naming none of the three is rejected. With sync_pr, the same title/description are also pushed to the node's pull request, as the project's GitHub account — rejected, before anything is written, when the node records no PR or when neither a title nor a description was given.",
            stack_object(
                json!({
                    "node_id": node_id("WorkQueue node id to edit."),
                    "title": { "type": "string", "description": "New PR title; omit to leave it unchanged." },
                    "description": { "type": "string", "description": "New PR description / body; omit to leave it unchanged." },
                    "branch_suggestion": { "type": "string", "description": "New suggested branch name; editable only while the node owns no branch." },
                    "sync_pr": { "type": "boolean", "description": "Also push the new title/description to the node's pull request. Rejected when the node has no PR." }
                }),
                &["node_id"],
            ),
        ),
        tool_def(
            PR_DELETE_PLANNED,
            "Remove a node from a stack's plan, reparenting its children onto that node's parents so the DAG stays connected (a deleted root's children become roots). Refuses a node whose PR is open — merge or close it first. The node's branch, worktree and child session are left untouched and reported back as now unowned.",
            stack_object(
                json!({ "node_id": node_id("WorkQueue node id to remove from the plan.") }),
                &["node_id"],
            ),
        ),
        tool_def(
            PR_SET_STATUS,
            "Set an explicit lifecycle status on a stack node — done (finished without a merge), on-hold, blocked (a reason note is required), merged or closed — or clear an explicit status back to the derived one with kind derived. An explicit status outranks every derived status and survives a refresh; the derived kinds themselves (needs-repoint, has-conflicts, ready-to-merge, up-to-date) are never settable.",
            stack_object(
                json!({
                    "node_id": node_id("WorkQueue node id to annotate."),
                    "kind": { "type": "string", "enum": ["done", "on-hold", "blocked", "merged", "closed", "derived"], "description": "The status to set, or derived to clear an explicit status back to the derived one." },
                    "note": { "type": "string", "description": "The reason for the status; required for blocked." }
                }),
                &["node_id", "kind"],
            ),
        ),
        tool_def(
            PR_ADOPT,
            "Bring an existing pull request into a stack as a node bound to its head branch and PR reference, carrying the PR's title, body and live phase, choosing which existing nodes it stacks on (empty for a root). Refuses a PR whose head branch is already bound to a node, and an unknown or cycle-forming parent. The adopted node has no child session.",
            stack_object(
                json!({
                    "pull_number": { "type": "integer", "minimum": 1, "description": "Number of the existing pull request to bring into the stack." },
                    "parents": parents
                }),
                &["pull_number"],
            ),
        ),
    ];
    // `#workqueue` 6/14: the four link tools follow the plan tools; the owner has them.
    defs.extend(crate::work_item_link_tools::work_item_link_tool_defs());
    // `#workqueue` 7/14: then the three annotation tools.
    defs.extend(
        tddy_tool_engine_session_tools::work_item_annotation_tools::work_item_annotation_tool_defs(
        ),
    );
    // `#workqueue` 9/14: the two lineage tools follow the link tools; the owner has them.
    defs.extend(crate::work_queue_lineage_tools::work_queue_lineage_tool_defs());
    // `#workqueue` 10/14: the waves tool follows the lineage tools; read-only.
    defs.push(crate::work_queue_waves_tools::work_queue_waves_tool_def());
    // `#queue-truth` 6/12: the limits tool follows the waves tool; the owner has it.
    defs.push(crate::work_queue_limits_tools::work_queue_limits_tool_def());
    // `#workqueue` 11/14: the commit-flow reads follow the lineage tools; the owner has them.
    defs.extend(tddy_tool_engine_session_tools::work_item_commit_flow_tools::work_item_commit_flow_tool_defs());
    // `#workqueue` 13/14: the schedule tools follow the commit-flow reads; the owner has them.
    defs.extend(crate::work_queue_schedule_tools::work_queue_schedule_tool_defs());
    // The work item file tools: what an item carries, attached and detached on the queue.
    defs.extend(crate::work_item_file_tools::work_item_file_tool_defs());
    // `#pr-groups` 1/5: the group tools close the list.
    defs.extend(crate::work_group_tools::work_group_tool_defs());
    // `#queue-truth` 3/12: the open-PR tool follows the group tools; the owner has it.
    defs.extend(crate::work_item_open_pr_tools::work_item_open_pr_tool_defs());
    // `#queue-truth` 9/12: the operator-question tools follow the open-PR tool; the owner has them.
    defs.extend(crate::work_item_decision_tools::work_item_decision_tool_defs());
    // `#queue-truth` 11/12: the report tool follows the operator-question tools; a session an item
    // addresses has it too.
    defs.extend(crate::work_item_report_tools::work_item_report_tool_defs());
    defs
}

/// A tool schema of `properties` plus the host argument.
pub(super) fn object(properties: Value, required: &[&str]) -> Value {
    let mut properties = properties;
    properties[TARGET_DAEMON_INSTANCE_ID] = json!({
        "type": "string",
        "description": "The host that holds the stack, as work_queue_list reports it in its daemon_instance_id; empty for this host."
    });
    json!({ "type": "object", "properties": properties, "required": required })
}

/// [`object`] plus [`STACK_ID`].
pub(super) fn stack_object(properties: Value, required: &[&str]) -> Value {
    let mut properties = properties;
    properties[STACK_ID] = json!({
        "type": "string",
        "description": "The work queue, as work_queue_list answers its queue_id — the id of the session that owns it. The calling session's own queue when omitted."
    });
    object(properties, required)
}
