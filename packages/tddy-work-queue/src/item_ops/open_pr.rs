//! Opening an item's pull request through the queue (`#queue-truth` 3/12): the PR is opened from the
//! item's branch and assigned to the item in the same call, so the queue knows every PR a streak
//! opens.

use tddy_changeset_api::api::changeset::AssignedPr;
use tddy_github_api::api::pr_api::GithubPrApi;

use super::WorkQueueHome;

/// What `work_item_open_pr` asks for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenPrInput<'a> {
    pub item_id: &'a str,
    /// The PR's base; `None` — the item's line parent's branch, else the trunk.
    pub base: Option<&'a str>,
    /// `None` — the item's title.
    pub title: Option<&'a str>,
    /// `None` — the item's description.
    pub body: Option<&'a str>,
    pub draft: bool,
    /// The project's trunk (`master`), the base of a root item.
    pub trunk: &'a str,
    /// `owner/name`, for the PR's URL.
    pub repo: &'a str,
}

/// Open `input.item_id`'s pull request as `gh` and assign it to the item; answers the assignment.
///
/// Refused before GitHub is called — so a refusal leaves no orphan PR — when the item is unknown,
/// already has a PR, or records no branch (the refusal names the push to make).
pub fn open_item_pr(
    home: &(impl WorkQueueHome + ?Sized),
    input: &OpenPrInput<'_>,
    gh: &dyn GithubPrApi,
) -> Result<AssignedPr, String> {
    // TODO(open-pr): implement
    let _ = (home.read_stack(), input, gh);
    Err(format!(
        "work_item_open_pr: not implemented yet (item {})",
        input.item_id
    ))
}
