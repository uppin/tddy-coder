//! [`resolve_chain_base_ref`](crate::session_chain::resolve_chain_base_ref) for an async caller
//! (`#deaf-peer` 1/5).
//!
//! Resolving a PR-stack node's base fetches its remote — a blocking `git fetch` that may wait as
//! long as the remote-git bound. Run inline in an async handler it holds a runtime worker for all
//! of that; 2026-12-19 three daemon workers sat in it for ten hours. This runs it on the blocking
//! pool instead, so the handler's worker stays free while the fetch waits.

use crate::api::session_worktree_git::SpawnedBranch;
use std::path::PathBuf;
use tddy_git_api::api::GitPlumbing;
use tddy_git_exec_contract::GitProgram;

/// [`resolve_chain_base_ref`](crate::session_chain::resolve_chain_base_ref) on the blocking pool.
/// Same answers, same refusals; a resolution that could not finish (its task panicked or was
/// cancelled) is a refusal naming that.
pub async fn resolve_chain_base_ref_off_worker(
    git: GitProgram,
    plumbing: std::sync::Arc<dyn GitPlumbing>,
    fs: std::sync::Arc<dyn tddy_fs_contract::Fs>,
    sessions_base: PathBuf,
    work_queue_parent: Option<String>,
    spawned: SpawnedBranch<'_>,
) -> Result<Option<String>, String> {
    let repo_root = spawned.repo_root.to_path_buf();
    let work_item_id = spawned.work_item_id.to_string();
    let new_branch_name = spawned.new_branch_name.to_string();
    tokio::task::spawn_blocking(move || {
        crate::session_chain::resolve_chain_base_ref(
            &git,
            plumbing.as_ref(),
            std::sync::Arc::clone(&fs),
            &sessions_base,
            work_queue_parent.as_deref(),
            SpawnedBranch {
                repo_root: &repo_root,
                work_item_id: &work_item_id,
                new_branch_name: &new_branch_name,
            },
        )
    })
    .await
    .map_err(|e| format!("the chain-base resolution failed to finish: {e}"))?
}
