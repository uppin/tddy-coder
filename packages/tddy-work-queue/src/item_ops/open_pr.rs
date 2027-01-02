//! Opening an item's pull request through the queue (`#queue-truth` 3/12): the PR is opened from the
//! item's branch and assigned to the item in the same call, so the queue knows every PR a streak
//! opens.

use tddy_changeset_api::api::changeset::{AssignedPr, WorkItem, WorkQueue};
use tddy_github_api::api::pr_api::GithubPrApi;
use tddy_work_queue_rules::item_links;

use super::WorkQueueHome;

pub use crate::api::items::OpenPrInput;

/// Open `input.item_id`'s pull request as `gh` and assign it to the item; answers the assignment.
///
/// Refused before GitHub is called — so a refusal leaves no orphan PR — when the item is unknown,
/// already has a PR, or records no branch (the refusal names the push to make).
pub fn open_item_pr(
    home: &(impl WorkQueueHome + ?Sized),
    input: &OpenPrInput<'_>,
    gh: &dyn GithubPrApi,
) -> Result<AssignedPr, String> {
    const OP: &str = "work_item_open_pr";
    let item_id = input.item_id;
    let queue = home
        .read_stack()
        .map_err(|e| format!("{OP}: failed to read the queue: {e}"))?
        .ok_or_else(|| format!("{OP}: the queue holds no items"))?;
    let item = queue
        .node(item_id)
        .ok_or_else(|| format!("{OP}: item '{item_id}' not found"))?;
    let head = head_branch_of(item)
        .ok_or_else(|| {
            format!("{OP}: item '{item_id}' records no branch — push the item's branch first")
        })?
        .to_string();
    if let Some(pr) = &item.pr {
        return Err(format!(
            "{OP}: item '{item_id}' already has pull request #{} ({})",
            pr.number, pr.url
        ));
    }
    let base = base_of(&queue, item, input);
    let title = input.title.unwrap_or(item.title.as_str());
    let body = input.body.unwrap_or(item.description.as_str());
    let number = if input.draft {
        gh.create_draft_pr(&head, &base, title, body)
    } else {
        gh.create_pr(&head, &base, title, body)
    }
    .map_err(|e| format!("{OP}: opening the pull request of {head} onto {base} failed: {e}"))?;
    let assigned = AssignedPr {
        number,
        url: format!("https://github.com/{}/pull/{number}", input.repo),
        head_branch: head,
    };
    record_assignment(home, item_id, &assigned)?;
    Ok(assigned)
}

/// Record the opened PR on the item. A failure here leaves a PR open on GitHub, so it says so.
fn record_assignment(
    home: &(impl WorkQueueHome + ?Sized),
    item_id: &str,
    assigned: &AssignedPr,
) -> Result<(), String> {
    const OP: &str = "work_item_open_pr";
    let number = assigned.number;
    let mut assignment = Ok(());
    home.update_stack(|queue| {
        assignment = item_links::assign_pr(queue, item_id, assigned.clone());
    })
    .map_err(|e| {
        format!("{OP}: pull request #{number} was opened, but the queue could not be written: {e}")
    })?;
    assignment.map_err(|e| {
        format!("{OP}: pull request #{number} was opened, but could not be assigned: {e}")
    })
}

fn head_branch_of(item: &WorkItem) -> Option<&str> {
    item.branch
        .as_deref()
        .map(str::trim)
        .filter(|branch| !branch.is_empty())
}

/// The base the caller named, else the branch of the item's line parent, else the trunk.
fn base_of(queue: &WorkQueue, item: &WorkItem, input: &OpenPrInput<'_>) -> String {
    input
        .base
        .map(str::trim)
        .filter(|base| !base.is_empty())
        .map(str::to_string)
        .or_else(|| {
            let parent = item.parents.first()?;
            queue
                .node(parent)
                .and_then(head_branch_of)
                .map(str::to_string)
        })
        .unwrap_or_else(|| input.trunk.to_string())
}
