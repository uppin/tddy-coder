//! Land and propagate (`#workqueue` 14/14), behind a git port and a GitHub port.
//!
//! - **Propagate** an item: fetch; read its inbox live from git; refuse unless its local branch is
//!   clean, pushed and level with its remote (the refusal names the state and the actions that fix it,
//!   and `force` never overrides it); pre-flight the propagation conditions (`force` skips only the
//!   predicted-conflict one); rebase onto the line parent's tip in its own worktree; push with lease;
//!   retarget its PR when the line parent changed.
//! - **Land** a range of the derived line: for each item, refuse unless its merge conditions are met;
//!   merge its PR; propagate each successor onto the new base before taking the next item; stop at the
//!   first item that cannot land, naming why.
//!
//! The immediate `work_item_merge` / `work_item_repoint` tools call these (land one item / propagate
//! one item); the moved recipe functions they replace are deleted by `/green`.

use tddy_changeset_api::api::changeset::MergeMethod;

use crate::api::landing::{
    EngineRefusal, LandItem, LandReport, LocalBranchState, PropagateRequest, Propagated, QueueGit,
    QueueGithub,
};

/// The actions that bring a local branch level with its remote, in order.
fn actions_for(state: LocalBranchState) -> Vec<&'static str> {
    match state {
        LocalBranchState::InSync => Vec::new(),
        LocalBranchState::Dirty => vec!["commit"],
        LocalBranchState::Unpushed | LocalBranchState::Unpublished => vec!["push"],
        LocalBranchState::Unpulled => vec!["pull"],
        LocalBranchState::Diverged => vec!["pull", "push"],
    }
}

/// Propagate one item.
pub async fn propagate(
    git: &dyn QueueGit,
    gh: &dyn QueueGithub,
    request: &PropagateRequest,
) -> Result<Propagated, EngineRefusal> {
    git.fetch().await?;
    let state = git.local_branch_state(&request.branch).await?;
    if state != LocalBranchState::InSync {
        return Err(EngineRefusal::LocalBranch {
            state,
            actions: actions_for(state),
        });
    }
    if !request.base_checks_green {
        return Err(EngineRefusal::Preflight {
            condition: "checks",
            detail: format!("the checks on `{}` are not green", request.onto),
        });
    }
    if !request.force {
        let conflicts = git
            .predicted_conflicts(&request.branch, &request.onto)
            .await?;
        if !conflicts.is_empty() {
            return Err(EngineRefusal::Preflight {
                condition: "conflicts",
                detail: format!("rebasing would conflict in {}", conflicts.join(", ")),
            });
        }
    }
    let commits_taken = git.inbox_count(&request.branch, &request.onto).await?;
    let expected = git.tip(&request.branch).await?;
    git.rebase_onto(&request.branch, &request.onto).await?;
    git.push_with_lease(&request.branch, &expected).await?;
    if let (Some(number), Some(base)) = (request.pr_number, request.retarget_to.as_deref()) {
        gh.retarget(number, base).await?;
    }
    Ok(Propagated {
        item_id: request.item_id.clone(),
        onto: request.onto.clone(),
        commits_taken,
    })
}

/// Land `line` by `method` (`#queue-truth` 2/12): every item is merged by `method`.
///
/// Each item is merged, then each successor is propagated onto the new base before the next item is
/// taken; the first item that cannot land (or whose successor cannot be propagated) ends the run.
pub async fn land_with(
    git: &dyn QueueGit,
    gh: &dyn QueueGithub,
    line: &[LandItem],
    method: MergeMethod,
) -> LandReport {
    let mut report = LandReport::default();
    for item in line {
        if let Some((condition, detail)) = &item.held_up_on {
            report.stopped_at = Some((item.item_id.clone(), format!("{condition}: {detail}")));
            return report;
        }
        match gh.merge_with(item.pr_number, method).await {
            Ok(sha) => report.landed.push((item.item_id.clone(), sha)),
            Err(error) => {
                report.stopped_at = Some((item.item_id.clone(), error.0));
                return report;
            }
        }
        for successor in &item.successors {
            match propagate(git, gh, successor).await {
                Ok(done) => report.propagated.push(done),
                Err(refusal) => {
                    report.stopped_at = Some((successor.item_id.clone(), refusal.to_string()));
                    return report;
                }
            }
        }
    }
    report
}

/// Land `line` (derived-line order, the requested waves only), squashing each merge: [`land_with`]
/// by [`MergeMethod::Squash`].
pub async fn land(git: &dyn QueueGit, gh: &dyn QueueGithub, line: &[LandItem]) -> LandReport {
    land_with(git, gh, line, MergeMethod::Squash).await
}

/// What holds `view`'s schedule up, as `(condition, detail)`: the first blocked condition, else the
/// first waiting one; `None` when every condition is met.
pub fn held_up_on(
    view: &tddy_work_queue_rules::schedule::ScheduleView,
) -> Option<(String, String)> {
    use tddy_work_queue_rules::schedule::ConditionState;
    [ConditionState::Blocked, ConditionState::Waiting]
        .into_iter()
        .find_map(|state| view.conditions.iter().find(|c| c.state == state))
        .map(|c| (c.name.to_string(), c.detail.clone()))
}
