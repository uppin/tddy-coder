//! The integration base a session persisted, which resume and follow-up worktree operations reuse.

use std::path::Path;
use tddy_git_api::api::{GitPlumbing, GitRemoteSshEnv};
use tddy_git_exec_contract::GitProgram;

use crate::store::read_changeset_on;

/// Resolves which integration base ref resume / follow-up worktree operations must use for this session.
///
/// Prefers persisted [`crate::changeset::Changeset::effective_worktree_integration_base_ref`], then
/// [`crate::changeset::Changeset::worktree_integration_base_ref`], otherwise the plumbing's default integration base resolution.
pub fn resolve_persisted_worktree_integration_base_for_session(
    git: &GitProgram,
    plumbing: &dyn GitPlumbing,
    fs: &dyn tddy_fs_contract::Fs,
    session_dir: &Path,
    repo_root: &Path,
) -> Result<String, String> {
    resolve_persisted_worktree_integration_base_for_session_with_ssh_env(
        git,
        plumbing,
        fs,
        session_dir,
        repo_root,
        &GitRemoteSshEnv::ambient(),
    )
}

/// [`resolve_persisted_worktree_integration_base_for_session`] with a settled ssh environment,
/// used when it must fetch to resolve the default base.
pub fn resolve_persisted_worktree_integration_base_for_session_with_ssh_env(
    git: &GitProgram,
    plumbing: &dyn GitPlumbing,
    fs: &dyn tddy_fs_contract::Fs,
    session_dir: &Path,
    repo_root: &Path,
    ssh_env: &GitRemoteSshEnv,
) -> Result<String, String> {
    log::info!(
        "resolve_persisted_worktree_integration_base_for_session: session_dir={} repo={}",
        session_dir.display(),
        repo_root.display()
    );
    let cs = read_changeset_on(fs, session_dir).map_err(|e| e.to_string())?;
    if let Some(ref eff) = cs.effective_worktree_integration_base_ref {
        log::debug!(
            "resolve_persisted_worktree_integration_base_for_session: using persisted effective ref={}",
            eff
        );
        return Ok(eff.clone());
    }
    if let Some(ref user) = cs.worktree_integration_base_ref {
        log::debug!(
            "resolve_persisted_worktree_integration_base_for_session: using persisted user chain ref={}",
            user
        );
        return Ok(user.clone());
    }
    let resolved =
        plumbing.resolve_default_integration_base_ref_with_ssh_env(git, repo_root, ssh_env)?;
    log::debug!(
        "resolve_persisted_worktree_integration_base_for_session: no persisted base; resolved default={}",
        resolved
    );
    Ok(resolved)
}
