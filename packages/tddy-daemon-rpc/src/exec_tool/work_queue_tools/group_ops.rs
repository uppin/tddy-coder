//! The `work_group_*` tools on the daemon (`#pr-groups` 1/5).
//!
//! Membership edits run under the queue's record lock through `tddy_work_queue::item_ops::groups`.
//! A PR no item holds yet is adopted first (`adopt_pr_as_stack_node`, as the project's account). A
//! stack number is read once from GitHub (`tddy_github::stacks::GithubStackApi`). `work_group_status`
//! reads the members' statuses through the inbox, as `work_queue_status` does, and folds the roll-up
//! with `tddy_work_queue::group_rollup`.

use serde_json::{json, Value};
use tddy_core::changeset::WorkQueue;
use tddy_github::pr_api::{GithubPrInsightApi, PrDetail, PrState};
use tddy_github::stacks::GithubStack;
use tddy_service::proto::work_queue::{GroupRollupView, PrStatusView, WorkItemStatus};
use tddy_tool_engine::work_group_tools::{GroupSlot, MemberSource, WorkGroupOp};
use tddy_work_queue::item_ops::groups::{
    add_member, create_group, make_group, member_for_pull, members_in_order, move_member,
    remove_member, MemberPlacement,
};
use tddy_work_queue::item_ops::{adopt_pr_as_stack_node, AdoptedPrFacts, WorkQueueHome};

use crate::exec_tool::work_queue_tools::{GithubSource, OpEnv};

use super::DaemonStackTools;

impl DaemonStackTools {
    /// Run one group tool against `env`'s queue and answer its JSON.
    pub(super) async fn group_op_through_inbox(
        &self,
        env: OpEnv,
        github: GithubSource,
        op: WorkGroupOp,
    ) -> Result<Value, String> {
        if let WorkGroupOp::Status { group_id } = op {
            return self.group_status_through_inbox(env, github, group_id).await;
        }
        // The store's locks and GitHub are all blocking.
        tokio::task::spawn_blocking(move || group_mutation(&env, &github, op))
            .await
            .map_err(|e| format!("the group operation failed to finish: {e}"))?
    }

    /// `work_group_status`: the members' statuses read through the inbox (after the same refresh
    /// `work_queue_status` runs), the roll-up folded from them, and the members in group order.
    /// A refresh that could not be made is `refresh_error` in the answer, never hidden.
    async fn group_status_through_inbox(
        &self,
        env: OpEnv,
        github: GithubSource,
        group_id: String,
    ) -> Result<Value, String> {
        let refresh = self.refresh_through_inbox(&env, github).await;
        let refresh_error = refresh.err();
        let read_env = env.clone();
        let queue = tokio::task::spawn_blocking(move || read_queue(&read_env))
            .await
            .map_err(|e| format!("the group status failed to finish: {e}"))??;
        // The inbox the statuses are read through; a daemon without one answers from the stored
        // record, the way `work_queue_status` does — the roll-up folds from whatever the members'
        // rows read.
        let site = self
            .pull_requests
            .site_for_session(
                &self.os_user,
                &self.caller_session_id,
                &env.project_id,
                &self.session_token,
            )
            .ok();
        let mut rows = match site {
            Some(site) => {
                tddy_work_queue::inbox_reads::work_queue_status_view(
                    &site.inbox,
                    &site.repo,
                    &queue,
                )
                .await
                .items
            }
            None => {
                let stored = queue.clone();
                tokio::task::spawn_blocking(move || stored_status_rows(&stored))
                    .await
                    .map_err(|e| format!("the group status failed to finish: {e}"))?
            }
        };
        let members =
            members_in_order(&queue, &group_id).map_err(|e| format!("work_group_status: {e}"))?;
        let rollup = rows
            .iter()
            .find(|item| item.item_id == group_id)
            .and_then(|item| item.group.clone())
            .ok_or_else(|| format!("work_group_status: group '{group_id}' reads no roll-up"))?;
        let member_rows: Vec<Value> = members
            .iter()
            .filter_map(|id| rows.iter().find(|item| &item.item_id == id).map(member_row))
            .collect();
        let mut answer = json!({
            "group_id": group_id,
            "rollup": rollup_json(&rollup),
            "members": member_rows,
        });
        if let Some(reason) = refresh_error {
            answer["refresh_error"] = Value::String(reason);
        }
        Ok(answer)
    }
}

/// One member's row, the shape a `work_queue_status` row carries.
fn member_row(status: &WorkItemStatus) -> Value {
    json!({
        "item_id": status.item_id,
        "pr": status.pr.as_ref().map(|pr| json!({
            "exists": pr.exists,
            "number": pr.number,
            "url": pr.url,
            "state": pr.state,
        })),
        "has_checks": status.has_checks,
        "checks_running": status.checks_running,
        "checks_failed": status.checks_failed,
        "checks_succeeded": status.checks_succeeded,
        "wave": status.wave,
        "binding_needs": status.binding_needs,
    })
}

/// The status rows of the stored record alone — the phase each item's recorded `pr_status` (or its
/// assigned PR's existence) carries, its wave and binding needs, no live PR state and no checks —
/// the way `work_queue_status` answers when the inbox is unavailable. Each group's roll-up is
/// folded from these rows.
fn stored_status_rows(queue: &WorkQueue) -> Vec<WorkItemStatus> {
    let derived = tddy_work_queue::waves::queue_waves(
        &tddy_work_queue::waves::wave_items(queue),
        &tddy_work_queue::lineage::dependencies_of(queue),
        &tddy_work_queue::waves::merged_items(queue),
    )
    .ok();
    let mut rows: Vec<WorkItemStatus> = queue
        .nodes
        .iter()
        .map(|item| {
            let pr_exists = item.pr.is_some() || item.pr_status.is_some();
            WorkItemStatus {
                item_id: item.node_id.clone(),
                pr: Some(PrStatusView {
                    exists: pr_exists,
                    number: item.pr.as_ref().map_or(0, |pr| pr.number),
                    url: item
                        .pr
                        .as_ref()
                        .map_or_else(String::new, |pr| pr.url.clone()),
                    ..Default::default()
                }),
                wave: derived
                    .as_ref()
                    .and_then(|derived| {
                        derived
                            .waves
                            .iter()
                            .position(|wave| wave.contains(&item.node_id))
                    })
                    .map_or(0, |index| index as u32 + 1),
                binding_needs: derived
                    .as_ref()
                    .and_then(|derived| {
                        derived.readiness.iter().find(|(id, _)| id == &item.node_id)
                    })
                    .map(|(_, needs)| needs.clone())
                    .unwrap_or_default(),
                ..Default::default()
            }
        })
        .collect();
    tddy_work_queue::group_rollup::attach_to_rows(queue, derived.as_ref(), &mut rows);
    rows
}

/// The roll-up as the answer carries it.
fn rollup_json(view: &GroupRollupView) -> Value {
    json!({
        "phase": view.phase,
        "member_count": view.member_count,
        "merged": view.merged,
        "open": view.open,
        "planned": view.planned,
        "closed": view.closed,
        "checks_running": view.checks_running,
        "checks_failed": view.checks_failed,
        "checks_succeeded": view.checks_succeeded,
        "attention": view.attention.iter().map(|attention| json!({
            "item_id": attention.item_id,
            "reason": attention.reason,
        })).collect::<Vec<_>>(),
    })
}

/// Run one membership edit on the queue `env` names, under its write lock.
///
/// `edit` is applied to a candidate built from the freshly-read queue and the candidate is written
/// only when it is accepted: a refusing edit leaves the queue unchanged, and its refusal is the
/// answer. `update_stack` re-reads before applying its closure, so the candidate never describes a
/// queue that was not written.
fn edit_queue(
    env: &OpEnv,
    tool_name: &str,
    edit: impl FnOnce(&mut WorkQueue) -> Result<(), String>,
) -> Result<(), String> {
    let home = env.home()?;
    let mut refusal: Option<String> = None;
    home.update_stack(|queue| {
        let mut candidate = queue.clone();
        match edit(&mut candidate) {
            Ok(()) => *queue = candidate,
            Err(reason) => refusal = Some(reason),
        }
    })
    .map_err(|e| format!("{tool_name}: failed to write queue: {e}"))?;
    match refusal {
        Some(reason) => Err(reason),
        None => Ok(()),
    }
}

/// The queue `env` names, read under no lock (a caller that then edits re-reads under the lock).
fn read_queue(env: &OpEnv) -> Result<WorkQueue, String> {
    env.stack()
}

/// The group operation `op` asks for, on the queue `env` names — the blocking half of the group
/// tools: every store and GitHub access here is synchronous.
fn group_mutation(env: &OpEnv, github: &GithubSource, op: WorkGroupOp) -> Result<Value, String> {
    match op {
        WorkGroupOp::Create {
            title,
            description,
            item_id,
            stack_numbers,
            pull_numbers,
        } => {
            let group_id = match item_id {
                Some(item_id) => {
                    edit_queue(env, "work_group_create", |queue| {
                        make_group(queue, &item_id).map_err(|e| e.to_string())
                    })?;
                    item_id
                }
                None => {
                    let home = env.home()?;
                    let mut group_id = String::new();
                    home.update_stack(|queue| group_id = create_group(queue, &title, &description))
                        .map_err(|e| format!("work_group_create: failed to write queue: {e}"))?;
                    group_id
                }
            };
            if !stack_numbers.is_empty() || !pull_numbers.is_empty() {
                let stacks = github.stacks().map_err(|e| {
                    format!("work_group_create: the project's GitHub stacks could not be read: {e}")
                })?;
                let gh = github.client().map_err(|e| {
                    format!("work_group_create: the project's GitHub could not be reached: {e}")
                })?;
                for number in &stack_numbers {
                    let stack = stacks
                        .get_stack(*number)
                        .map_err(|e| format!("work_group_create: reading stack #{number}: {e}"))?;
                    add_stack_pulls(env, &*gh, &group_id, &stack)?;
                }
                for number in &pull_numbers {
                    add_pull(
                        env,
                        &*gh,
                        &group_id,
                        *number,
                        MemberPlacement::Free { position: None },
                    )?;
                }
            }
            group_answer(env, &group_id)
        }
        WorkGroupOp::AddMember {
            group_id,
            member,
            into,
            position,
        } => {
            match member {
                MemberSource::Item(item_id) => {
                    let placement = placement_of(&into, position);
                    edit_queue(env, "work_group_add_member", |queue| {
                        add_member(queue, &group_id, &item_id, placement.clone())
                            .map_err(|e| e.to_string())
                    })?;
                }
                MemberSource::Pull(pull_number) => {
                    let gh = github.client().map_err(|e| {
                        format!(
                            "work_group_add_member: the project's GitHub could not be reached: {e}"
                        )
                    })?;
                    add_pull(
                        env,
                        &*gh,
                        &group_id,
                        pull_number,
                        placement_of(&into, position),
                    )?;
                }
                MemberSource::Stack(stack_number) => {
                    // A stack member ignores `into` and `position`: the whole registered stack
                    // becomes a new stack of the group, bottom first.
                    let stack = github
                        .stacks()
                        .map_err(|e| format!("work_group_add_member: the project's GitHub stacks could not be read: {e}"))?
                        .get_stack(stack_number)
                        .map_err(|e| format!("work_group_add_member: reading stack #{stack_number}: {e}"))?;
                    let gh = github.client().map_err(|e| {
                        format!(
                            "work_group_add_member: the project's GitHub could not be reached: {e}"
                        )
                    })?;
                    add_stack_pulls(env, &*gh, &group_id, &stack)?;
                }
            }
            group_answer(env, &group_id)
        }
        WorkGroupOp::RemoveMember { group_id, item_id } => {
            edit_queue(env, "work_group_remove_member", |queue| {
                remove_member(queue, &group_id, &item_id).map_err(|e| e.to_string())
            })?;
            Ok(json!({ "group_id": group_id, "removed": item_id }))
        }
        WorkGroupOp::MoveMember {
            group_id,
            item_id,
            into,
            position,
        } => {
            let placement = placement_of(&into, position);
            edit_queue(env, "work_group_move_member", |queue| {
                move_member(queue, &group_id, &item_id, placement.clone())
                    .map_err(|e| e.to_string())
            })?;
            Ok(json!({ "group_id": group_id }))
        }
        WorkGroupOp::Status { .. } => Err(
            "work_group_status is served through the GitHub inbox, not this blocking dispatcher"
                .to_string(),
        ),
    }
}

/// The group's members after the edit, as the answer carries them.
fn group_answer(env: &OpEnv, group_id: &str) -> Result<Value, String> {
    let queue = read_queue(env)?;
    let members = members_in_order(&queue, group_id).map_err(|e| format!("work_group: {e}"))?;
    Ok(json!({ "group_id": group_id, "members": members }))
}

/// The `MemberPlacement` an `into` slot and a position name.
fn placement_of(slot: &GroupSlot, position: Option<usize>) -> MemberPlacement {
    match slot {
        GroupSlot::Free => MemberPlacement::Free { position },
        GroupSlot::Stack(index) => MemberPlacement::Stack {
            index: *index,
            position,
        },
        GroupSlot::NewStack => MemberPlacement::NewStack { number: None },
    }
}

/// Add the pulls of one registered stack to `group_id`, bottom first, as a new stack of the group.
fn add_stack_pulls(
    env: &OpEnv,
    gh: &(impl GithubPrInsightApi + ?Sized),
    group_id: &str,
    stack: &GithubStack,
) -> Result<(), String> {
    // Each member is resolved (reused, else adopted) on its own write before the group is edited,
    // so the edit itself never reaches GitHub mid-lock.
    let mut members = Vec::new();
    for pull in &stack.pulls {
        members.push(member_of_pull(
            env,
            gh,
            pull.number,
            Some(&pull.head_branch),
        )?);
    }
    edit_queue(env, "work_group_add_member", |queue| {
        for (position, member) in members.iter().enumerate() {
            let placement = if position == 0 {
                MemberPlacement::NewStack {
                    number: Some(stack.number),
                }
            } else {
                // The new stack is the group's last: the first member just created it.
                let index = queue
                    .node(group_id)
                    .and_then(|group| group.group.as_ref())
                    .map_or(0, |group| group.stacks.len().saturating_sub(1));
                MemberPlacement::Stack {
                    index,
                    position: None,
                }
            };
            add_member(queue, group_id, member, placement).map_err(|e| e.to_string())?;
        }
        Ok(())
    })
}

/// Add one pull request to `group_id` at `placement`: the item holding it is reused, else the PR
/// is adopted as a new item.
fn add_pull(
    env: &OpEnv,
    gh: &(impl GithubPrInsightApi + ?Sized),
    group_id: &str,
    pull_number: u64,
    placement: MemberPlacement,
) -> Result<(), String> {
    let member = member_of_pull(env, gh, pull_number, None)?;
    edit_queue(env, "work_group_add_member", |queue| {
        add_member(queue, group_id, &member, placement.clone()).map_err(|e| e.to_string())
    })
}

/// The queue item that holds pull request `pull_number` — by its assigned PR, else by its branch
/// being the PR's `head_branch` — else the PR adopted as a new item. `head_branch` is the PR's
/// head branch when the caller already read it (a stack listing names it); the adopt path reads
/// the PR itself.
fn member_of_pull(
    env: &OpEnv,
    gh: &(impl GithubPrInsightApi + ?Sized),
    pull_number: u64,
    head_branch: Option<&str>,
) -> Result<String, String> {
    if let Some(head_branch) = head_branch {
        let holder = member_for_pull(&read_queue(env)?, pull_number, head_branch);
        return holder.map_or_else(|| adopt_pr(env, gh, pull_number), Ok);
    }
    let pr = read_pr(gh, pull_number)?;
    let holder = member_for_pull(&read_queue(env)?, pull_number, &pr.head_branch);
    holder.map_or_else(|| adopt_from(env, pull_number, &pr), Ok)
}

/// Adopt pull request `pull_number` as a new item of the queue.
fn adopt_pr(
    env: &OpEnv,
    gh: &(impl GithubPrInsightApi + ?Sized),
    pull_number: u64,
) -> Result<String, String> {
    let pr = read_pr(gh, pull_number)?;
    adopt_from(env, pull_number, &pr)
}

/// Adopt `pull_number` from the PR detail already read, and record it as the new item's assigned
/// PR (`WorkItem.pr`) — the group member's reads key on it.
fn adopt_from(env: &OpEnv, pull_number: u64, pr: &PrDetail) -> Result<String, String> {
    let home = env.home()?;
    let node = adopt_pr_as_stack_node(
        &home,
        AdoptedPrFacts {
            pull_number,
            title: pr.title.clone(),
            body: pr.body.clone(),
            head_branch: pr.head_branch.clone(),
            url: pr.url.clone(),
            phase: pr_phase(pr.state).to_string(),
        },
        vec![],
    )
    .map_err(|e| format!("adopting PR #{pull_number} as a work item: {e}"))?;
    let assigned = tddy_core::changeset::AssignedPr {
        number: pull_number,
        url: pr.url.clone(),
        head_branch: pr.head_branch.clone(),
    };
    let node_id = node.node_id.clone();
    let mut failure: Option<String> = None;
    home.update_stack(|queue| {
        if let Err(e) = tddy_work_queue::item_ops::item_links::assign_pr(queue, &node_id, assigned)
        {
            failure = Some(e.to_string());
        }
    })
    .map_err(|e| format!("adopting PR #{pull_number}: assigning it to the new item: {e}"))?;
    if let Some(reason) = failure {
        return Err(format!("adopting PR #{pull_number}: {reason}"));
    }
    Ok(node.node_id)
}

fn read_pr(gh: &(impl GithubPrInsightApi + ?Sized), pull_number: u64) -> Result<PrDetail, String> {
    gh.get_pr(pull_number)
        .map_err(|e| format!("reading PR #{pull_number}: {e}"))
}

/// `WorkItem.pr_status.phase`'s vocabulary for a PR's live state — a draft is still in play.
fn pr_phase(state: PrState) -> &'static str {
    match state {
        PrState::Open | PrState::Draft => "open",
        PrState::Merged => "merged",
        PrState::Closed => "closed",
    }
}
