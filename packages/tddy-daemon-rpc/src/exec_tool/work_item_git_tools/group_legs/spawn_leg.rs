//! The spawn leg (`#pr-groups` 5/5): `work_group_spawn_session`, the queue owner's — the group's
//! one session starts on its first unmerged member's branch through the daemon's start path and
//! is recorded as the group's `session_id`.

use std::path::PathBuf;
use std::time::Duration;

use serde_json::{json, Value};

use tddy_projects::project_storage::find_project_on;
use tddy_tool_engine_api::api::project_home::ProjectHomePort;
use tddy_tool_engine_api::api::start_ledger::StartState;
use tddy_tool_engine_api::api::start_session_args::StartSessionArgs;
use tddy_tool_engine_session_tools::work_queue_tools::WorkQueueToolPort;
use tddy_work_queue_rules::group_session::{
    brief_members, first_unmerged_member, group_session_brief,
};

use super::super::git_work;
use super::{live_holder_of, the_branchs_worktree, DaemonStackGitTools};

/// What the spawn needs settled before it may start anything: the queue as the preflight read it
/// (the brief is built from that one read), the project's trunk (the brief's bases resolve
/// against it) and the first unmerged member's branch — the branch the session starts on, whose
/// worktree it adopts.
struct SpawnPreflight {
    queue: tddy_changeset_format::changeset::WorkQueue,
    trunk: String,
    branch: String,
}

impl DaemonStackGitTools {
    /// `work_group_spawn_session`: start the group's one session on its first unmerged member's
    /// branch and record it as the group's session.
    pub(crate) async fn work_group_spawn_session(
        &self,
        caller: &tddy_tool_engine_session_tools::work_queue_tools::WorkQueueCaller,
        queue_id: &str,
        group_id: &str,
        session_type: Option<String>,
        model: Option<String>,
        prompt: Option<String>,
    ) -> Result<Value, String> {
        let preflight = self.spawn_preflight(caller, queue_id, group_id).await?;
        self.start_and_record(
            caller,
            queue_id,
            group_id,
            preflight,
            session_type,
            model,
            prompt,
        )
        .await
    }

    /// Every check the spawn makes before it starts anything: the group is a group here, it has a
    /// member left to start on, no live session of its own, and no live member session holding
    /// the worktree the group session would adopt.
    async fn spawn_preflight(
        &self,
        caller: &tddy_tool_engine_session_tools::work_queue_tools::WorkQueueCaller,
        queue_id: &str,
        group_id: &str,
    ) -> Result<SpawnPreflight, String> {
        let refused = |why: String| format!("work_group_spawn_session: {why}");
        let queue = self
            .store
            .read(&caller.project_id, queue_id)
            .map_err(|e| refused(e.to_string()))?
            .stack;
        let group = queue
            .node(group_id)
            .filter(|node| node.is_group())
            .ok_or_else(|| {
                refused(format!(
                    "item '{group_id}' is not a group of work queue {queue_id}"
                ))
            })?;
        let member_id = first_unmerged_member(&queue, group_id).ok_or_else(|| {
            refused(format!(
                "every member of group '{group_id}' has merged (or none has a branch) — \
                 there is no member to start its session on"
            ))
        })?;
        let records = self
            .home
            .target_records()
            .await
            .map_err(|e| refused(format!("{e:#}")))?;
        let live_group_session = group.session_id.clone().filter(|session_id| {
            records
                .iter()
                .any(|record| record.session_id == *session_id && record.is_active)
        });
        if let Some(live) = live_group_session {
            return Err(refused(format!(
                "group '{group_id}' already has the live session {live} — stop it before starting another"
            )));
        }
        // The project's trunk and the first member's branch and worktree: a project read and git,
        // blocking, like every git step.
        let member_id = member_id.clone();
        let caller_session_id = caller.session_id.clone();
        let projects_dir = self.projects_dir.clone();
        let project_id = caller.project_id.clone();
        let queue_for_git = queue.clone();
        let group_id_for_git = group_id.to_string();
        let fs = std::sync::Arc::clone(&self.fs);
        let git = std::sync::Arc::clone(&self.stacks.git);
        let host_git = crate::installed_host_git(&self.stacks.host_git)
            .map_err(|status| refused(status.message().to_string()))?;
        let (trunk, branch, holder) = tokio::task::spawn_blocking(move || {
            let project = find_project_on(fs.as_ref(), &projects_dir, &project_id)
                .map_err(|e| format!("project {project_id} could not be read: {e:#}"))?
                .ok_or_else(|| format!("project {project_id} is not registered on this host"))?;
            let trunk = git_work::project_default_branch(
                &git,
                &*host_git,
                &fs,
                &projects_dir,
                &project,
            );
            let member = brief_members(&queue_for_git, &group_id_for_git, &trunk)
                .into_iter()
                .find(|member| member.item_id == member_id)
                .and_then(|member| member.branch)
                .ok_or_else(|| {
                    format!(
                        "work_group_spawn_session: member '{member_id}' records no branch, though it \
                         was the first unmerged member"
                    )
                })?;
            let repo_root = PathBuf::from(&project.main_repo_path);
            let holder = the_branchs_worktree(&git, &*host_git, &repo_root, &member).and_then(|worktree| {
                live_holder_of(&records, &caller_session_id, &worktree)
                    .map(|session_id| (session_id, worktree))
            });
            Ok((trunk, member, holder))
        })
        .await
        .map_err(|e| refused(format!("the spawn's git reads failed to finish: {e}")))?
        .map_err(&refused)?;
        if let Some((session_id, worktree)) = holder {
            return Err(refused(format!(
                "the worktree at {} for branch '{branch}' — the one the group session would adopt — \
                 is held by the live session {session_id}",
                worktree.display()
            )));
        }
        Ok(SpawnPreflight {
            queue,
            trunk,
            branch,
        })
    }

    /// Start the session the preflight allows and record it as the group's: the brief as the
    /// initial prompt, the caller's own type and model as the defaults (as `work_item_spawn_session`
    /// does), the start polled to its end, the session recorded on the group item.
    #[allow(clippy::too_many_arguments)]
    async fn start_and_record(
        &self,
        caller: &tddy_tool_engine_session_tools::work_queue_tools::WorkQueueCaller,
        queue_id: &str,
        group_id: &str,
        preflight: SpawnPreflight,
        session_type: Option<String>,
        model: Option<String>,
        prompt: Option<String>,
    ) -> Result<Value, String> {
        let refused = |why: String| format!("work_group_spawn_session: {why}");
        let SpawnPreflight {
            queue,
            trunk,
            branch,
        } = preflight;
        let caller_dir = tddy_changeset_format::session_lifecycle::unified_session_dir_path(
            &self.sessions_base,
            &caller.session_id,
        );
        let caller_meta = tddy_changeset_api::api::session_metadata::read_session_metadata_on(
            self.fs.as_ref(),
            &caller_dir,
        )
        .ok();
        let session_type = session_type
            .or_else(|| {
                caller_meta
                    .as_ref()
                    .and_then(|meta| meta.session_type.clone())
            })
            .filter(|value| !value.trim().is_empty())
            .ok_or_else(|| {
                "work_group_spawn_session: no session_type named and the caller records none"
                    .to_string()
            })?;
        let model = model
            .or_else(|| caller_meta.as_ref().and_then(|meta| meta.model.clone()))
            .unwrap_or_default();
        let brief =
            group_session_brief(&queue, group_id, &trunk, prompt.as_deref()).map_err(&refused)?;
        let args = StartSessionArgs {
            session_type,
            model,
            work_queue_parent: caller.session_id.clone(),
            work_queue_parent_daemon_instance_id: self.stacks.daemon_instance_id(),
            work_item_id: group_id.to_string(),
            branch_worktree_intent: "work_on_selected_branch".to_string(),
            selected_branch_to_work_on: branch,
            initial_prompt: brief,
            ..StartSessionArgs::default()
        };
        let handle = self
            .group_session_start
            .start_session(&caller.project_id, &caller.session_id, args)
            .await
            .map_err(|e| refused(format!("{e:#}")))?;
        let child = self.await_the_start(caller, group_id, &handle).await?;
        // The group records its session the field a member does, so the session is addressed by
        // the queue and offered the group-session tools alone.
        self.store
            .update(&caller.project_id, queue_id, |stack| {
                if let Some(node) = stack.nodes.iter_mut().find(|node| node.node_id == group_id) {
                    node.session_id = Some(child.clone());
                }
            })
            .map_err(|e| refused(format!("recording the session on the group: {e}")))?;
        Ok(json!({ "session_id": child, "group_id": group_id }))
    }

    /// Poll the started handle until it names its session — at most the same 120s the node spawn
    /// waits — or the reason it failed.
    async fn await_the_start(
        &self,
        caller: &tddy_tool_engine_session_tools::work_queue_tools::WorkQueueCaller,
        group_id: &str,
        handle: &tddy_tool_engine_api::api::start_ledger::StartHandle,
    ) -> Result<String, String> {
        let refused = |why: String| format!("work_group_spawn_session: {why}");
        let deadline = tokio::time::Instant::now() + Duration::from_secs(120);
        loop {
            let started = self
                .group_session_start
                .get_session_start(&caller.session_id, &handle.start_id)
                .await
                .map_err(|e| refused(format!("{e:#}")))?;
            match started.state {
                StartState::Succeeded => {
                    return started.session_id.ok_or_else(|| {
                        refused("the start succeeded without naming its session".to_string())
                    });
                }
                StartState::Failed | StartState::Cancelled => {
                    return Err(refused(format!(
                        "starting group '{group_id}' failed: {}",
                        started
                            .error
                            .as_deref()
                            .unwrap_or("the start did not succeed")
                    )));
                }
                StartState::Running => {
                    if tokio::time::Instant::now() >= deadline {
                        return Err(refused(format!(
                            "starting group '{group_id}' did not finish within 120s"
                        )));
                    }
                    tokio::time::sleep(Duration::from_millis(50)).await;
                }
            }
        }
    }
}
