//! `work_item_open_pr` (`#queue-truth` 3/12): open an item's pull request as the project's GitHub
//! account and assign it to the item, in one call.

use serde_json::{json, Value};
use tddy_work_queue_api::api::items::OpenPrInput;
use tddy_work_queue_rules::item_links;

use super::github::GithubSource;
use super::ops::OpEnv;

/// What the caller named; the rest is the item's and the project's.
pub(super) struct OpenPrRequest {
    pub(super) item_id: String,
    pub(super) base: Option<String>,
    pub(super) title: Option<String>,
    pub(super) body: Option<String>,
    pub(super) draft: bool,
}

/// Open the item's PR through the queue's engine and answer the item's PR as stored. The trunk and
/// the repository are the project's, resolved here: the agent's input names neither.
pub(super) fn open_pr(
    env: &OpEnv,
    github: &GithubSource,
    request: OpenPrRequest,
) -> Result<Value, String> {
    let gh = github.client()?;
    let repo = github.repo()?;
    let trunk_ref = github.default_branch()?;
    let trunk = crate::work_queue::lineage::trunk_branch_of(&trunk_ref);
    let home = env.home()?;
    env.engine.get()?.open_item_pr(
        &home,
        &OpenPrInput {
            item_id: &request.item_id,
            base: request.base.as_deref(),
            title: request.title.as_deref(),
            body: request.body.as_deref(),
            draft: request.draft,
            trunk,
            repo: &repo,
        },
        &*gh,
    )?;
    let stack = env.stack()?;
    Ok(json!({
        "item_id": request.item_id,
        "pr": item_links::assigned_pr_of(&stack, &request.item_id).map(|pr| json!({
            "number": pr.number, "url": pr.url, "head_branch": pr.head_branch,
        })),
    }))
}
