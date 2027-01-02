use std::sync::Arc;

use crate::work_queue::schedules::ScheduleCtx;
use tddy_work_queue_api::api::engine::ChainHealthSite;

use tddy_tool_engine::work_queue_tools::WorkQueueOp;

use serde_json::Value;

use crate::exec_tool::work_queue_tools::{ops, GithubSource, OpEnv};

use crate::exec_tool::work_queue_tools::stack_tools::DaemonStackTools;

impl DaemonStackTools {
    /// `work_queue_status`: refresh every node's derived status from the PRs the daemon's GitHub inbox
    /// holds — one inbox read per branch, never a request of its own — and answer the nodes. A
    /// refresh that could not be made is `refresh_error` in the answer, never hidden.
    pub(super) async fn status_through_inbox(
        &self,
        env: OpEnv,
        github: GithubSource,
    ) -> Result<Value, String> {
        let project_id = env.project_id.clone();
        let queue_id = env.queue_id.clone();
        let sessions_base = env.sessions_base.clone();
        // The trunk the line edges end at, asked before the refresh takes the source.
        let (trunk_ref, github) = tokio::task::spawn_blocking(move || {
            let trunk_ref = github.default_branch();
            (trunk_ref, github)
        })
        .await
        .map_err(|e| format!("the stack operation failed to finish: {e}"))?;
        let refresh = self.refresh_through_inbox(&env, github).await;
        let refresh_error = refresh.err();
        // The store's locks are blocking.
        let fs = std::sync::Arc::clone(&self.fs);
        let (answer, stack) = tokio::task::spawn_blocking(move || {
            let answer = ops::status_answer(&fs, &env, refresh_error);
            let stack = env.stack();
            (answer, stack)
        })
        .await
        .map_err(|e| format!("the stack operation failed to finish: {e}"))?;
        let mut answer = answer?;
        if let (Ok(stack), Ok(trunk_ref)) = (stack, trunk_ref) {
            self.add_chain_health(
                &mut answer,
                &stack,
                crate::work_queue::lineage::trunk_branch_of(&trunk_ref),
                &project_id,
                queue_id.as_deref().unwrap_or(&self.caller_session_id),
                &sessions_base,
            )
            .await;
        }
        Ok(answer)
    }

    /// Each node's `chain_health` (`#workqueue` 12/14: its `leaks` and `line`), read through the inbox
    /// and the owner's checkout. Optional input: a queue whose GitHub cannot be read answers its nodes
    /// without it, the way the status never fails over one unreadable source.
    pub(crate) async fn add_chain_health(
        &self,
        answer: &mut Value,
        queue: &tddy_changeset_format::changeset::WorkQueue,
        trunk: &str,
        project_id: &str,
        queue_id: &str,
        sessions_base: &std::path::Path,
    ) {
        use crate::work_queue::chain_health as health;
        let Ok(site) = self.pull_requests.site_for_session(
            &self.os_user,
            &self.caller_session_id,
            project_id,
            &self.session_token,
        ) else {
            return;
        };
        let engine = match self.engine.get() {
            Ok(engine) => engine,
            Err(refusal) => {
                log::error!("the queue's chain health is not read: {refusal}");
                return;
            }
        };
        let line = engine
            .line_edges_through_inbox(site.inbox.as_ref(), &site.repo, queue, trunk)
            .await;
        let repo_root = tddy_changeset_api::api::session_metadata::repo_root_for_session(
            self.fs.as_ref(),
            &tddy_changeset_format::session_lifecycle::unified_session_dir_path(
                sessions_base,
                queue_id,
            ),
        );
        let Ok(git) = crate::resolved_git(&self.git) else {
            return;
        };
        let plumbing: std::sync::Arc<dyn tddy_git_api::api::GitPlumbing> =
            match crate::installed_host_git(&self.host_git) {
                Ok(host_git) => host_git,
                Err(refusal) => {
                    log::error!(
                        "the queue's chain health is not read: {}",
                        refusal.message()
                    );
                    return;
                }
            };
        let health_site = ChainHealthSite {
            git: &git,
            plumbing: &plumbing,
            inbox: &*site.inbox,
            repo: &site.repo,
            repo_root,
        };
        let found = engine.queue_chain_health(health_site, queue, &line).await;
        if let Some(nodes) = answer.get_mut("nodes").and_then(Value::as_array_mut) {
            for node in nodes {
                let id = node.get("node_id").and_then(Value::as_str).unwrap_or("");
                if let Some(h) = found.iter().find(|h| h.item_id == id) {
                    node["chain_health"] = health::health_json(h);
                }
            }
        }
    }

    /// `work_queue_graph`: each item's line edge read through the inbox (else its planned base) and
    /// the stored dependency edges. A GitHub that cannot be read is `unavailable_reason`, with the
    /// planned bases standing in.
    pub(super) async fn graph_through_inbox(
        &self,
        env: OpEnv,
        github: GithubSource,
    ) -> Result<Value, String> {
        let project_id = env.project_id.clone();
        let (queue, trunk_ref) = tokio::task::spawn_blocking(move || {
            Ok::<_, String>((env.stack()?, github.default_branch()?))
        })
        .await
        .map_err(|e| format!("the graph read failed to finish: {e}"))??;
        let trunk = crate::work_queue::lineage::trunk_branch_of(&trunk_ref);
        let site = self.pull_requests.site_for_session(
            &self.os_user,
            &self.caller_session_id,
            &project_id,
            &self.session_token,
        );
        Ok(match site {
            Ok(site) => {
                let graph = self
                    .engine
                    .get()?
                    .queue_graph(site.inbox.as_ref(), &site.repo, &queue, trunk)
                    .await;
                ops::graph_json(&graph, None)
            }
            Err(status) => {
                let graph = tddy_work_queue_rules::lineage::QueueGraph {
                    line: tddy_work_queue_rules::lineage::planned_line_edges(&queue, trunk),
                    dependencies: tddy_work_queue_rules::lineage::dependencies_of(&queue),
                };
                ops::graph_json(&graph, Some(status.message()))
            }
        })
    }

    /// `work_item_inbox` / `work_item_outbox`: the commit flow of one item, over line edges read through
    /// the inbox (else the planned bases, named in `unavailable_reason`), in the owner's checkout.
    pub(super) async fn commit_flow_through_inbox(
        &self,
        env: OpEnv,
        github: GithubSource,
        op: WorkQueueOp,
    ) -> Result<Value, String> {
        use crate::work_queue::commit_flow as flow;
        let project_id = env.project_id.clone();
        let queue_id = env.queue_id.clone();
        let sessions_base = env.sessions_base.clone();
        let (queue, trunk_ref) = tokio::task::spawn_blocking(move || {
            Ok::<_, String>((env.stack()?, github.default_branch()?))
        })
        .await
        .map_err(|e| format!("the commit flow read failed to finish: {e}"))??;
        let trunk = crate::work_queue::lineage::trunk_branch_of(&trunk_ref);
        let site = crate::work_queue::commit_flow::flow_site(
            &self.fs,
            flow::FlowInputs {
                pull_requests: self.pull_requests.as_ref(),
                os_user: &self.os_user,
                sessions_base: &sessions_base,
                queue_id: queue_id.as_deref().unwrap_or(&self.caller_session_id),
                caller_session_id: &self.caller_session_id,
                project_id: &project_id,
                session_token: &self.session_token,
                queue: &queue,
                trunk,
                engine: &self.engine,
                host_git: &self.host_git,
            },
        )
        .await?;
        let reason = site.unavailable_reason.clone();
        match op {
            WorkQueueOp::Inbox { item_id } => {
                flow::check_item(&queue, &site, &item_id)?;
                let entries = flow::read_flow(
                    &(self.git)().map_err(|e| e.to_string())?,
                    &site,
                    move |f, items| f.inbox(items, &item_id),
                )
                .await?;
                Ok(flow::json::inbox(entries, &reason))
            }
            WorkQueueOp::Outbox { item_id } => {
                flow::check_item(&queue, &site, &item_id)?;
                let entries = flow::read_flow(
                    &(self.git)().map_err(|e| e.to_string())?,
                    &site,
                    move |f, items| f.outbox(items, &item_id),
                )
                .await?;
                Ok(flow::json::outbox(entries, &reason))
            }
            _ => Err("not a commit flow operation".to_string()),
        }
    }

    /// What holds each item's merge up, judged as an armed merge would be (`#workqueue` 14/14):
    /// `item -> (condition, detail)` for every item with a branch whose merge conditions are not all
    /// met. Nothing is armed or stored — the schedules are evaluated and dropped.
    pub(crate) async fn merge_holdups(
        &self,
        project_id: &str,
        queue_id: &str,
    ) -> Result<std::collections::HashMap<String, (String, String)>, String> {
        let github = GithubSource {
            fs: std::sync::Arc::clone(&self.fs),
            git: std::sync::Arc::clone(&self.git),
            host_git: self.host_git.clone(),
            projects_dir: self.store.projects_dir().to_path_buf(),
            project_id: project_id.to_string(),
            os_user: self.os_user.clone(),
            identity: self.identity.clone(),
            github_cli: self.github_cli.clone(),
            clients: self.github.clone(),
        };
        let trunk_ref = tokio::task::spawn_blocking(move || github.default_branch())
            .await
            .map_err(|e| format!("the merge conditions failed to be read: {e}"))??;
        let trunk = crate::work_queue::lineage::trunk_branch_of(&trunk_ref);
        let queue = self
            .store
            .read(project_id, queue_id)
            .map(|record| record.stack)
            .map_err(|e| e.to_string())?;
        let ctx = ScheduleCtx {
            fs: &self.fs,
            git: &self.git,
            host_git: &self.host_git,
            worktrees: self.worktrees.as_deref(),
            store: &self.store,
            pull_requests: self.pull_requests.as_ref(),
            os_user: &self.os_user,
            sessions_base: &self.sessions_base,
            project_id,
            queue_id,
            caller_session_id: &self.caller_session_id,
            session_token: &self.session_token,
            trunk,
            armed_by: &self.os_user,
            engine: &self.engine,
        };
        Ok(ctx.merge_holdups(&queue).await)
    }

    /// `work_item_schedule`, `work_queue_schedule_wave`, `work_item_unschedule` and
    /// `work_queue_schedules`: armed merges and propagations, their conditions read through the inbox.
    pub(super) async fn schedules_through_inbox(
        &self,
        env: OpEnv,
        github: GithubSource,
        op: WorkQueueOp,
    ) -> Result<Value, String> {
        use crate::work_queue::schedules::{json, ScheduleCtx};
        let trunk_ref = tokio::task::spawn_blocking(move || github.default_branch())
            .await
            .map_err(|e| format!("the schedule operation failed to finish: {e}"))??;
        let trunk = crate::work_queue::lineage::trunk_branch_of(&trunk_ref);
        let queue_id = env.queue_id.clone();
        let ctx = ScheduleCtx {
            fs: &self.fs,
            git: &self.git,
            host_git: &self.host_git,
            worktrees: self.worktrees.as_deref(),
            store: &env.store,
            pull_requests: self.pull_requests.as_ref(),
            os_user: &self.os_user,
            sessions_base: &env.sessions_base,
            project_id: &env.project_id,
            queue_id: queue_id.as_deref().unwrap_or(&self.caller_session_id),
            caller_session_id: &self.caller_session_id,
            session_token: &self.session_token,
            trunk,
            armed_by: &self.os_user,
            engine: &self.engine,
        };
        let changes_schedules = matches!(
            op,
            WorkQueueOp::Schedule { .. }
                | WorkQueueOp::ScheduleWave { .. }
                | WorkQueueOp::Unschedule { .. }
        );
        let answered = match op {
            WorkQueueOp::Schedule {
                item_id,
                kind,
                skip_review,
                merge_method,
            } => ctx
                .arm_item(&item_id, &kind, skip_review, merge_method)
                .await
                .map(json::schedule),
            WorkQueueOp::ScheduleWave {
                wave,
                skip_review,
                merge_method,
            } => ctx
                .arm_wave(wave, skip_review, merge_method)
                .await
                .map(|(views, reason)| json::schedules(views, &reason)),
            WorkQueueOp::Unschedule { item_id } => ctx
                .disarm(&item_id)
                .await
                .map(|(views, reason)| json::schedules(views, &reason)),
            WorkQueueOp::Schedules => ctx
                .list()
                .await
                .map(|(views, reason)| json::schedules(views, &reason)),
            _ => return Err("not a schedule operation".to_string()),
        }
        .map_err(|e| e.to_string());
        if changes_schedules && answered.is_ok() {
            // `#workqueue` 14/14: what is already met fires now, and the queue is watched from here on.
            crate::work_queue::schedule_watch::after_arming(
                crate::work_queue::schedule_watch::WatchInputs {
                    fs: std::sync::Arc::clone(&self.fs),
                    source: crate::work_queue::land::GitEnvSource {
                        fs: std::sync::Arc::clone(&self.fs),
                        git: std::sync::Arc::clone(&self.git),
                        host_git: self.host_git.clone(),
                        identity: self.armer.identity(
                            &self.fs,
                            self.vaults.clone(),
                            self.user_resolver.clone(),
                            self.identity_probe.clone(),
                            self.forked_gh.clone(),
                        ),
                        github_cli: self.github_cli.clone(),
                        clients: self.github.clone(),
                        terminals: self.terminals.clone(),
                        notification_bus: self.notification_bus.clone(),
                        // TODO(daemon-git-key): the key gate does not reach this port — the
                        // recorded oversized `work_queue_tools.rs` takes nothing. A schedule
                        // armed through the work-queue tool fires with no settle, as today;
                        // recorded in docs/dev/todo/.
                        git_key_gate: None,
                        configured_ssh: None,
                        worktrees: self.worktrees.clone(),
                        git_ops: self.git_ops.clone(),
                        engine: self.engine.clone(),
                    },
                    pull_requests: Arc::clone(&self.pull_requests),
                    store: self.store.clone(),
                    sessions_base: self.sessions_base.clone(),
                    os_user: self.os_user.clone(),
                    address: tddy_service_interface::proto::work_queue::WorkQueueAddress {
                        project_id: env.project_id.clone(),
                        queue_id: queue_id
                            .clone()
                            .unwrap_or_else(|| self.caller_session_id.clone()),
                        daemon_instance_id: self.daemon_instance_id.clone(),
                    },
                    armer: self.armer.clone(),
                },
            )
            .await;
        }
        answered
    }

    pub(super) async fn refresh_through_inbox(
        &self,
        env: &OpEnv,
        github: GithubSource,
    ) -> Result<(), String> {
        let read_env = env.clone();
        let inputs = tokio::task::spawn_blocking(move || ops::refresh_inputs(&read_env, &github))
            .await
            .map_err(|e| format!("the status refresh failed to finish: {e}"))??;
        let site = self
            .pull_requests
            .site_for_session(
                &self.os_user,
                &self.caller_session_id,
                &env.project_id,
                &self.session_token,
            )
            .map_err(|status| status.message().to_string())?;
        let views = self
            .engine
            .get()?
            .assemble_views_through_inbox(
                self.fs.as_ref(),
                &inputs.planner_dir,
                &env.sessions_base,
                &inputs.stack,
                site.inbox.as_ref(),
                &site.repo,
            )
            .await
            .map_err(|e| format!("assemble views: {e}"))?;
        let persist_env = env.clone();
        let default_branch = inputs.default_branch;
        tokio::task::spawn_blocking(move || {
            ops::persist_derived_statuses(&persist_env, &views, &default_branch)
        })
        .await
        .map_err(|e| format!("the status refresh failed to finish: {e}"))?
    }
}
