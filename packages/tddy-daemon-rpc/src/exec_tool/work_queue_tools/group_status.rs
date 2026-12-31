use crate::exec_tool::work_queue_tools::group_ops::read_queue;
use crate::exec_tool::work_queue_tools::group_ops::status_rows;
use crate::exec_tool::work_queue_tools::stack_tools::DaemonStackTools;
use crate::exec_tool::work_queue_tools::{
    group_ops::status_rows::rollup_json, GithubSource, OpEnv,
};
use serde_json::{json, Value};
use tddy_work_queue_rules::groups::members_in_order;

impl DaemonStackTools {
    /// `work_group_status`: the members' statuses read through the inbox (after the same refresh
    /// `work_queue_status` runs), the roll-up folded from them, and the members in group order.
    /// A refresh that could not be made is `refresh_error` in the answer, never hidden.
    pub(super) async fn group_status_through_inbox(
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
        let engine = self.engine.get()?;
        let rows = match site {
            Some(site) => {
                engine
                    .work_queue_status_view(site.inbox.as_ref(), &site.repo, &queue)
                    .await
                    .items
            }
            None => {
                let stored = queue.clone();
                tokio::task::spawn_blocking(move || {
                    status_rows::stored_status_rows(engine.as_ref(), &stored)
                })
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
            .filter_map(|id| {
                rows.iter()
                    .find(|item| &item.item_id == id)
                    .map(status_rows::member_row)
            })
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
