use crate::exec_tool::work_queue_tools::group_ops::through_tool_github;
use crate::exec_tool::work_queue_tools::stack_tools::DaemonStackTools;
use crate::exec_tool::work_queue_tools::GithubSource;
use crate::exec_tool::work_queue_tools::OpEnv;
use crate::work_queue::stack_follow::sync_group;
use crate::work_queue::stack_follow::{
    ensure_follower, real_now_ms, FollowedQueue, StackFollowInputs,
};
use serde_json::{json, Value};
use tddy_session_activity::work_queue_activity::Actor;

impl DaemonStackTools {
    /// `#pr-groups` 4/5: keep a follower on the queue `env` names — a group op may have registered
    /// or synced a stack. Skipped when the caller has no GitHub inbox to follow through.
    pub(super) async fn ensure_stack_follower(&self, env: &OpEnv) {
        self.ensure_stack_follower_on(self.followed_queue(env))
            .await;
    }

    /// [`Self::ensure_stack_follower`] for the queue already resolved.
    pub(super) async fn ensure_stack_follower_on(&self, queue: FollowedQueue) {
        let Some(site) = self
            .pull_requests
            .site_for_session(
                &self.os_user,
                &self.caller_session_id,
                &queue.project_id,
                &self.session_token,
            )
            .ok()
        else {
            return;
        };
        ensure_follower(StackFollowInputs { queue, site });
    }

    /// The queue `env` names — its own when the tool named none — followed as the caller's session.
    pub(super) fn followed_queue(&self, env: &OpEnv) -> FollowedQueue {
        FollowedQueue {
            store: env.store.clone(),
            project_id: env.project_id.clone(),
            queue_id: env
                .queue_id
                .clone()
                .unwrap_or_else(|| self.caller_session_id.clone()),
            os_user: self.os_user.clone(),
            bus: self.notification_bus.clone(),
            actor: Actor::Agent {
                session_id: self.caller_session_id.clone(),
            },
            now_ms: real_now_ms(),
            engine: self.engine.clone(),
        }
    }

    /// `work_group_sync_stack`: re-read the group's registered stacks now and apply what changed,
    /// as the stack follower does on its own — through the tool's GitHub, not the inbox (a suite
    /// scripts it here, as it scripts every group tool's GitHub).
    pub(super) async fn sync_stack_through_inbox(
        &self,
        env: &OpEnv,
        github: GithubSource,
        group_id: &str,
    ) -> Result<Value, String> {
        let applied = sync_group(
            &through_tool_github::ThroughToolGithub::new(github, env.project_id.clone()),
            &self.followed_queue(env),
            group_id,
        )
        .await?;
        let changes: Vec<Value> = applied.iter().map(|change| change.as_json()).collect();
        Ok(json!({ "group_id": group_id, "changes": changes }))
    }
}
