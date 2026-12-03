//! The `work_group_*` tools on the daemon (`#pr-groups` 1/5).
//!
//! Membership edits run under the queue's record lock through `tddy_work_queue::item_ops::groups`.
//! A PR no item holds yet is adopted first (`adopt_pr_as_work_item`, as the project's account). A
//! stack number is read once from GitHub (`tddy_github::stacks::GithubStackApi`). `work_group_status`
//! reads the members' statuses through the inbox, as `work_queue_status` does, and folds the roll-up
//! with `tddy_work_queue::group_rollup`.

use serde_json::Value;
use tddy_tool_engine::work_group_tools::WorkGroupOp;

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
        let _ = (env, github, op);
        // TODO(group-model): implement
        Err("the work item group tools are not implemented yet (#pr-groups 1/5)".to_string())
    }
}
