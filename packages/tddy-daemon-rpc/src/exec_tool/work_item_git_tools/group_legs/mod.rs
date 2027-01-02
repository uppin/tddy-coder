//! The group-session legs on the daemon (`#pr-groups` 5/5), beside the node legs
//! ([`super::item_git_legs`]) and the blocking git work ([`super::git_work`]).
//!
//! - `work_group_spawn_session` — the queue owner's: it starts the group's one session on the
//!   first unmerged member's branch through the daemon's start path ([`GroupSessionStarts`]),
//!   records it as the group's `session_id`, and refuses a group with a live session, with no
//!   unmerged member, or whose first member's worktree a live member session holds
//!   ([`spawn_leg`]).
//! - `work_group_member_worktree` — the session the group records alone (the access rule is
//!   [`tddy_tool_engine_session_tools::work_group_session_tools::member_worktree_branch`], nothing else): it
//!   answers the member's existing worktree or creates one behind the free-space gate
//!   ([`WorktreeFreeSpace`],
//!   [`tddy_worktree_service_api::api::filesystem_space::LOW_FREE_SPACE_BYTES`])
//!   ([`member_worktree_leg`]).
//!
//! Both run their git and disk work blocking, like [`super::git_work::run_git_work`].
//!
//! Feature doc: docs/ft/coder/pr-stacking.md § Work item groups.
//! PRD: docs/ft/coder/1-WIP/PRD-2026-12-03-work-item-group-session.md.

mod member_worktree_leg;
mod ports;
mod spawn_leg;

pub use ports::{GroupSessionStarts, WorktreeFreeSpace};
pub(crate) use ports::{HomeGroupSessionStarts, HostWorktreeFreeSpace};

use std::path::Path;

use serde_json::Value;
use tddy_rpc::Status;
use tddy_tool_engine_session_tools::work_group_session_tools::WORK_GROUP_MEMBER_WORKTREE;
use tddy_tool_engine_session_tools::work_group_tools::WORK_GROUP_SPAWN_SESSION;
use tddy_tool_engine_session_tools::work_queue_tools::{addressed_stack_id, WorkQueueCaller};
use tddy_worktree_service_rules::session_target::TargetRecord;

use super::{git_work, DaemonStackGitTools};

/// The two group-session tools' arguments, as the daemon legs read them. `group_id` (and, for the
/// member-worktree tool, `item_id`) is required; `queue_id` falls back to the caller's own queue.
pub(crate) struct GroupSessionToolArgs {
    pub(crate) queue_id: Option<String>,
    pub(crate) group_id: String,
    pub(crate) item_id: Option<String>,
    pub(crate) session_type: Option<String>,
    pub(crate) model: Option<String>,
    pub(crate) prompt: Option<String>,
}

/// The group-session arguments `args_json` carries for `tool`, or the refusal naming what is
/// missing.
pub(super) fn group_session_tool_args_of(
    tool: &str,
    args_json: &str,
) -> Result<GroupSessionToolArgs, Status> {
    let args: Value = if args_json.trim().is_empty() {
        Value::Object(Default::default())
    } else {
        serde_json::from_str(args_json)
            .map_err(|e| Status::invalid_argument(format!("{tool}: invalid arguments: {e}")))?
    };
    let string = |key: &str| {
        args.get(key)
            .and_then(Value::as_str)
            .filter(|value| !value.trim().is_empty())
            .map(str::to_string)
    };
    let required = |key: &str| {
        string(key).ok_or_else(|| {
            Status::invalid_argument(format!("{tool}: invalid arguments: missing field `{key}`"))
        })
    };
    Ok(GroupSessionToolArgs {
        queue_id: string("queue_id"),
        group_id: required("group_id")?,
        item_id: if tool == WORK_GROUP_MEMBER_WORKTREE {
            Some(required("item_id")?)
        } else {
            string("item_id")
        },
        session_type: string("session_type"),
        model: string("model"),
        prompt: string("prompt"),
    })
}

/// Run one of the two group-session tools for `caller` on `port`, answering the tool's JSON or why
/// it was refused.
pub(super) async fn execute_group_session_tool(
    port: &DaemonStackGitTools,
    caller: &WorkQueueCaller,
    tool: &str,
    args: &GroupSessionToolArgs,
) -> Result<Value, String> {
    let queue_id = match addressed_stack_id(caller, tool, args.queue_id.as_deref()) {
        Err(why) => return Err(format!("{tool}: {why}")),
        Ok(Some(queue_id)) => queue_id,
        Ok(None) => return Err(format!("{tool}: names no work queue")),
    };
    match tool {
        WORK_GROUP_SPAWN_SESSION => {
            port.work_group_spawn_session(
                caller,
                &queue_id,
                &args.group_id,
                args.session_type.clone(),
                args.model.clone(),
                args.prompt.clone(),
            )
            .await
        }
        WORK_GROUP_MEMBER_WORKTREE => {
            let item_id = args
                .item_id
                .as_deref()
                .expect("the member-worktree tool's arguments require item_id");
            port.work_group_member_worktree(caller, &queue_id, &args.group_id, item_id)
                .await
        }
        other => Err(format!("{other} is not a group-session tool")),
    }
}

/// The worktree `repo_root` already keeps for `branch` — one checked out **on** the branch, not
/// merely at the same commit: another session's worktree that happens to sit at the branch's tip
/// is not the member's to reuse (and its holder is not the branch's). `None` when there is none.
pub(super) fn the_branchs_worktree(
    git: &tddy_git_exec_contract::GitResolver,
    plumbing: &dyn tddy_git_api::api::GitPlumbing,
    repo_root: &Path,
    branch: &str,
) -> Option<std::path::PathBuf> {
    let program = git().ok()?;
    let worktree = plumbing.worktree_path_for_branch(&program, repo_root, branch)?;
    (git_work::git(git, &worktree, &["rev-parse", "--abbrev-ref", "HEAD"])
        .ok()
        .as_deref()
        == Some(branch))
    .then_some(worktree)
}

/// The live session, other than `caller`, whose worktree is `path`; a dead session's record is
/// not a holder.
pub(super) fn live_holder_of(
    records: &[TargetRecord],
    caller: &str,
    path: &Path,
) -> Option<String> {
    records
        .iter()
        .filter(|record| record.is_active && record.session_id != caller)
        .filter(|record| {
            record
                .worktree
                .as_deref()
                .is_some_and(|held| same_path(held, path))
        })
        .map(|record| record.session_id.clone())
        .next()
}

/// Whether two worktree paths are the same one: equal as written, or the same directory once
/// canonicalized — a record may keep the path a session was started with while git reports the
/// resolved one.
fn same_path(a: &Path, b: &Path) -> bool {
    if a == b {
        return true;
    }
    match (a.canonicalize(), b.canonicalize()) {
        (Ok(a), Ok(b)) => a == b,
        _ => false,
    }
}
