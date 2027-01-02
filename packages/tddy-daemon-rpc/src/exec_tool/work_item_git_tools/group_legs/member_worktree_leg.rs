//! The member-worktree leg (`#pr-groups` 5/5): `work_group_member_worktree`, the session the
//! group records alone — the member's existing worktree, or a new one created behind the holder
//! check and the free-space gate.

use std::path::PathBuf;
use std::sync::Arc;

use serde_json::{json, Value};

use tddy_changeset_format::work_queue_store::WorkQueueStore;
use tddy_projects::project_storage::find_project_on;
use tddy_tool_engine_api::api::project_home::ProjectHomePort;
use tddy_tool_engine_session_tools::work_group_session_tools::{
    disk_allows_a_worktree, member_worktree_branch, MemberWorktreeRefusal,
};
use tddy_worktree_service_api::api::filesystem_space::LOW_FREE_SPACE_BYTES;
use tddy_worktree_service_rules::session_target::TargetRecord;

use super::{live_holder_of, the_branchs_worktree, DaemonStackGitTools, WorktreeFreeSpace};

impl DaemonStackGitTools {
    /// `work_group_member_worktree`: the member's worktree, reused or created, behind the holder
    /// and free-space checks. The access rule is the tool engine's [`member_worktree_branch`],
    /// served first — the queue's owner is not served this tool.
    pub(crate) async fn work_group_member_worktree(
        &self,
        caller: &tddy_tool_engine_session_tools::work_queue_tools::WorkQueueCaller,
        queue_id: &str,
        group_id: &str,
        item_id: &str,
    ) -> Result<Value, String> {
        let records = self
            .home
            .target_records()
            .await
            .map_err(|e| format!("work_group_member_worktree: {e:#}"))?;
        let env = MemberWorktreeEnv {
            git: std::sync::Arc::clone(&self.stacks.git),
            host_git: crate::installed_host_git(&self.stacks.host_git)
                .map_err(|status| format!("work_group_member_worktree: {}", status.message()))?,
            store: self.store.clone(),
            projects_dir: self.projects_dir.clone(),
            project_id: caller.project_id.clone(),
            queue_id: queue_id.to_string(),
            group_id: group_id.to_string(),
            item_id: item_id.to_string(),
            caller_session_id: caller.session_id.clone(),
            records,
            free_space: self.worktree_free_space.clone(),
        };
        let fs = std::sync::Arc::clone(&self.fs);
        tokio::task::spawn_blocking(move || run_member_worktree(&fs, &env))
            .await
            .map_err(|e| {
                format!("work_group_member_worktree: the worktree step failed to finish: {e}")
            })?
    }
}

/// What the blocking half of [`DaemonStackGitTools::work_group_member_worktree`] reads: the queue
/// and project on this host, the session records liveness is judged from, and the injected
/// free-space reading.
struct MemberWorktreeEnv {
    git: tddy_git_exec_contract::GitResolver,
    host_git: Arc<dyn tddy_git_api::api::HostGit>,
    store: WorkQueueStore,
    projects_dir: PathBuf,
    project_id: String,
    queue_id: String,
    group_id: String,
    item_id: String,
    caller_session_id: String,
    records: Vec<TargetRecord>,
    /// The free-space reading, or why this host has none.
    free_space: Result<Arc<dyn WorktreeFreeSpace>, String>,
}

/// The blocking half of [`DaemonStackGitTools::work_group_member_worktree`]: the access rule, the
/// holder check, the disk gate, then reuse or creation — every store, git and disk access here is
/// synchronous.
fn run_member_worktree(
    fs: &std::sync::Arc<dyn tddy_fs_contract::Fs>,
    env: &MemberWorktreeEnv,
) -> Result<Value, String> {
    let refused = |why: String| format!("work_group_member_worktree: {why}");
    let queue = env
        .store
        .read(&env.project_id, &env.queue_id)
        .map_err(|e| refused(e.to_string()))?
        .stack;
    let branch =
        member_worktree_branch(&queue, &env.caller_session_id, &env.group_id, &env.item_id)
            .map_err(|r| refused(refusal_of(&r)))?;
    let project = find_project_on(fs.as_ref(), &env.projects_dir, &env.project_id)
        .map_err(|e| {
            refused(format!(
                "project {} could not be read: {e:#}",
                env.project_id
            ))
        })?
        .ok_or_else(|| {
            refused(format!(
                "project {} is not registered on this host",
                env.project_id
            ))
        })?;
    let repo_root = PathBuf::from(&project.main_repo_path);
    if let Some(existing) = the_branchs_worktree(&env.git, &*env.host_git, &repo_root, &branch) {
        if let Some(session_id) = live_holder_of(&env.records, &env.caller_session_id, &existing) {
            return Err(refused(format!(
                "the worktree at {} for branch '{branch}' is held by the live session {session_id} \
                 — its session works there",
                existing.display()
            )));
        }
        return Ok(json!({
            "item_id": env.item_id,
            "branch": branch,
            "worktree": existing.to_string_lossy(),
        }));
    }
    // A worktree created on a nearly full disk dies mid-write; the floor is the daemon's own
    // low-space line, and the refusal names what is free and what is needed.
    let free_space = env
        .free_space
        .as_ref()
        .map_err(|why| refused(why.clone()))?;
    let free = free_space.free_bytes(&repo_root).ok_or_else(|| {
        refused(format!(
            "the free disk space at {} could not be measured",
            repo_root.display()
        ))
    })?;
    disk_allows_a_worktree(free, LOW_FREE_SPACE_BYTES).map_err(&refused)?;
    let git = (env.git)().map_err(|e| refused(e.to_string()))?;
    let created = env
        .host_git
        .add_worktree_for_existing_branch_on(
            &git,
            fs.as_ref(),
            &repo_root,
            &worktree_name_for_branch(&branch),
            &branch,
        )
        .map_err(&refused)?;
    Ok(json!({
        "item_id": env.item_id,
        "branch": branch,
        "worktree": created.to_string_lossy(),
    }))
}

/// The worktree name a member's branch gets: the branch with its `/` separators flattened, so the
/// same member's second call resolves the same path through the branch lookup. A path
/// already taken by an unrelated worktree is `add_worktree_for_existing_branch`'s error, never a
/// renamed second guess.
fn worktree_name_for_branch(branch: &str) -> String {
    branch.replace('/', "-")
}

/// Why [`member_worktree_branch`] refused, as the tool says it.
fn refusal_of(refusal: &MemberWorktreeRefusal) -> String {
    match refusal {
        MemberWorktreeRefusal::NotTheGroupSession { group_id } => format!(
            "this session is not the session of group '{group_id}' — the tool is offered to the \
             session the group records, and to no other"
        ),
        MemberWorktreeRefusal::NotAMember { item_id, group_id } => {
            format!("item '{item_id}' is not a member of group '{group_id}'")
        }
        MemberWorktreeRefusal::Merged { item_id } => {
            format!("member '{item_id}' has merged (or closed) — there is nothing left to work on")
        }
        MemberWorktreeRefusal::NoBranch { item_id } => {
            format!("member '{item_id}' has no branch to put a worktree on yet")
        }
    }
}
