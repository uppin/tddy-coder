//! The PR sync a work-queue edit triggers: after an edit changed which pull requests the queue's
//! items carry, the queue's own sync is told which it now carries (`#queue-truth` 7/12).

use tddy_work_queue_rules::pr_changes::assigned_prs;

use super::OpEnv;
use crate::exec_tool::work_queue_tools::stack_tools::DaemonStackTools;

impl DaemonStackTools {
    /// After an edit, make the queue's PR sync match the PRs its items now carry. Best effort — the
    /// queue itself is the source of truth, so a failure here changes no answer.
    pub(super) async fn sync_queue_prs(&self, env: &OpEnv) {
        let Some(syncs) = &self.queue_pr_syncs else {
            log::debug!("this host syncs no pull requests: the queue's edit syncs none");
            return;
        };
        let Some(sync) = syncs.for_user(&self.os_user) else {
            log::debug!(
                "this host cannot sync the pull requests of {}'s queues",
                self.os_user
            );
            return;
        };
        let Some(owner) = &env.queue_id else {
            return;
        };
        let Ok(queue) = env.stack() else {
            return;
        };
        sync.reconcile(owner, &assigned_prs(&queue)).await;
    }
}
