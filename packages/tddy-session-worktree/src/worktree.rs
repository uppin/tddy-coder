//! Git worktree management for daemon sessions.
//!
//! Worktrees are stored in `.worktrees/` relative to the repo root.
//!
//! The `git` plumbing these functions are built on is the [`GitPlumbing`] port of `tddy-git/api`,
//! passed in by the wiring; the pure ref rules are that interface's free functions.

use std::path::{Path, PathBuf};
use tddy_git_api::api::{
    local_branch_name, slugify_for_branch, validate_chain_pr_integration_base_ref,
    validate_integration_base_ref, GitPlumbing, GitRemoteSshEnv,
};
use tddy_git_exec_contract::GitProgram;

use crate::branch_worktree_intent;
use crate::changeset::BranchWorktreeIntent;
pub use crate::persisted_integration_base::{
    resolve_persisted_worktree_integration_base_for_session,
    resolve_persisted_worktree_integration_base_for_session_with_ssh_env,
};
use crate::store::{read_changeset_on, write_changeset_on};

/// Create worktree for a session using an explicit integration base ref (e.g. `origin/main`).
pub fn setup_worktree_for_session_with_integration_base(
    git: &GitProgram,
    plumbing: &dyn GitPlumbing,
    fs: &dyn tddy_fs_contract::Fs,
    repo_root: &Path,
    session_dir: &Path,
    integration_base_ref: &str,
) -> Result<PathBuf, String> {
    setup_worktree_for_session_with_integration_base_impl(
        git,
        plumbing,
        fs,
        repo_root,
        session_dir,
        integration_base_ref,
        &GitRemoteSshEnv::ambient(),
    )
}

/// [`setup_worktree_for_session_with_integration_base`] with a settled ssh environment: its
/// fetches run through that environment's agent instead of the daemon's own.
pub fn setup_worktree_for_session_with_integration_base_and_ssh_env(
    git: &GitProgram,
    plumbing: &dyn GitPlumbing,
    fs: &dyn tddy_fs_contract::Fs,
    repo_root: &Path,
    session_dir: &Path,
    integration_base_ref: &str,
    ssh_env: &GitRemoteSshEnv,
) -> Result<PathBuf, String> {
    setup_worktree_for_session_with_integration_base_impl(
        git,
        plumbing,
        fs,
        repo_root,
        session_dir,
        integration_base_ref,
        ssh_env,
    )
}

fn setup_worktree_for_session_with_integration_base_impl(
    git: &GitProgram,
    plumbing: &dyn GitPlumbing,
    fs: &dyn tddy_fs_contract::Fs,
    repo_root: &Path,
    session_dir: &Path,
    integration_base_ref: &str,
    ssh_env: &GitRemoteSshEnv,
) -> Result<PathBuf, String> {
    validate_integration_base_ref(integration_base_ref)?;
    log::info!(
        "setup_worktree_for_session_with_integration_base: repo={} ref={}",
        repo_root.display(),
        integration_base_ref
    );
    let mut cs = read_changeset_on(fs, session_dir).map_err(|e| e.to_string())?;

    branch_worktree_intent::validate_workflow_branch_intent(&cs)?;

    if let Some(ref wf) = cs.workflow {
        if let Some(intent) = wf.branch_worktree_intent {
            match intent {
                BranchWorktreeIntent::NewBranchFromBase => {
                    let new_name = wf.new_branch_name.clone().ok_or_else(|| {
                        "workflow.new_branch_name required for new_branch_from_base".to_string()
                    })?;
                    let start = wf
                        .selected_integration_base_ref
                        .as_deref()
                        .unwrap_or(integration_base_ref);
                    log::info!(
                        "setup_worktree_for_session_with_integration_base: intent=new_branch_from_base new_branch={} start_ref={}",
                        new_name,
                        start
                    );
                    plumbing.fetch_ref_for_workflow_with_ssh_env(git, repo_root, start, ssh_env)?;
                    let worktree_name = cs
                        .worktree_directory_basename()
                        .ok_or_else(|| "no worktree suggestion or name for worktree".to_string())?;
                    let (worktree_path, actual_branch) = plumbing.create_worktree_with_retry(
                        git,
                        fs,
                        repo_root,
                        &worktree_name,
                        &new_name,
                        Some(start),
                    )?;
                    cs.worktree = Some(worktree_path.to_string_lossy().to_string());
                    cs.branch = Some(actual_branch);
                    cs.repo_path = Some(worktree_path.to_string_lossy().to_string());
                    write_changeset_on(fs, session_dir, &cs).map_err(|e| e.to_string())?;
                    log::debug!(
                        "setup_worktree_for_session_with_integration_base: worktree_path={}",
                        worktree_path.display()
                    );
                    return Ok(worktree_path);
                }
                BranchWorktreeIntent::WorkOnSelectedBranch => {
                    // The request may name the branch the way a remote-branch picker does
                    // (`origin/<branch>`); the worktree has to be put on the *local* branch.
                    let branch_name = wf
                        .selected_branch_to_work_on
                        .as_deref()
                        .map(|b| local_branch_name(b).to_string())
                        .filter(|b| !b.is_empty())
                        .ok_or_else(|| {
                            "workflow.selected_branch_to_work_on required for work_on_selected_branch"
                                .to_string()
                        })?;
                    log::info!(
                        "setup_worktree_for_session_with_integration_base: intent=work_on_selected_branch branch={}",
                        branch_name
                    );
                    // The start always tries to fetch the selected branch from the integration
                    // base's remote first — the branch may have been pushed from another host and
                    // be unknown here. A failed fetch (offline host, deleted branch) is survived
                    // when the branch already resolves locally; only an unresolvable branch fails,
                    // and the error names the fetch failure. The integration base itself is not
                    // fetched here: the worktree is created from the branch, not from the base.
                    plumbing.fetch_selected_branch_before_checkout_with_ssh_env(
                        git,
                        repo_root,
                        integration_base_ref,
                        &branch_name,
                        ssh_env,
                    )?;
                    // A branch that exists only on `origin` — the state after the session that created
                    // it was deleted, or when it was pushed from another host — has no worktree here
                    // yet. That is not an error: `git worktree add` below creates the local tracking
                    // branch.
                    if let Some(existing) = plumbing.try_find_existing_worktree_for_branch_ref(
                        git,
                        repo_root,
                        &branch_name,
                    )? {
                        log::info!(
                            "setup_worktree_for_session_with_integration_base: reusing existing worktree {} for {} (no new git worktree add)",
                            existing.display(),
                            branch_name
                        );
                        // A reused worktree is where the session runs, never the session's own:
                        // the daemon did not cut it, so no teardown of this session may remove it
                        // (`records_its_own_worktree` reads `changeset.worktree` as exactly the
                        // worktree the daemon cut).
                        cs.branch = Some(branch_name.clone());
                        cs.repo_path = Some(existing.to_string_lossy().to_string());
                        write_changeset_on(fs, session_dir, &cs).map_err(|e| e.to_string())?;
                        return Ok(existing);
                    }
                    let worktree_name = cs
                        .worktree_directory_basename()
                        .ok_or_else(|| "no worktree suggestion or name for worktree".to_string())?;
                    let worktree_path = plumbing.add_worktree_for_existing_branch_on(
                        git,
                        fs,
                        repo_root,
                        &worktree_name,
                        &branch_name,
                    )?;
                    cs.worktree = Some(worktree_path.to_string_lossy().to_string());
                    cs.branch = Some(branch_name.clone());
                    cs.repo_path = Some(worktree_path.to_string_lossy().to_string());
                    write_changeset_on(fs, session_dir, &cs).map_err(|e| e.to_string())?;
                    log::debug!(
                        "setup_worktree_for_session_with_integration_base: worktree_path={}",
                        worktree_path.display()
                    );
                    return Ok(worktree_path);
                }
            }
        }
    }

    let branch = cs
        .branch_suggestion
        .clone()
        .or(cs.branch.clone())
        .or_else(|| {
            cs.name
                .as_ref()
                .map(|n| format!("feature/{}", slugify_for_branch(n)))
        })
        .ok_or("no branch suggestion or name for worktree")?;

    let worktree_name = cs
        .worktree_directory_basename()
        .ok_or_else(|| "no worktree suggestion or name for worktree".to_string())?;

    plumbing.fetch_integration_base_with_ssh_env(git, repo_root, integration_base_ref, ssh_env)?;

    if let Some(existing) =
        plumbing.try_find_existing_worktree_for_branch_ref(git, repo_root, &branch)?
    {
        log::info!(
            "setup_worktree_for_session_with_integration_base: reusing existing worktree {} for branch {} (no new git worktree add)",
            existing.display(),
            branch
        );
        // A reused worktree is where the session runs, never the session's own: the daemon did
        // not cut it, so no teardown of this session may remove it (`records_its_own_worktree`
        // reads `changeset.worktree` as exactly the worktree the daemon cut).
        cs.branch = Some(branch.clone());
        cs.repo_path = Some(existing.to_string_lossy().to_string());
        write_changeset_on(fs, session_dir, &cs).map_err(|e| e.to_string())?;
        return Ok(existing);
    }

    let (worktree_path, actual_branch) = plumbing.create_worktree_with_retry(
        git,
        fs,
        repo_root,
        &worktree_name,
        &branch,
        Some(integration_base_ref),
    )?;

    cs.worktree = Some(worktree_path.to_string_lossy().to_string());
    cs.branch = Some(actual_branch);
    cs.repo_path = Some(worktree_path.to_string_lossy().to_string());
    write_changeset_on(fs, session_dir, &cs).map_err(|e| e.to_string())?;

    log::debug!(
        "setup_worktree_for_session_with_integration_base: worktree_path={}",
        worktree_path.display()
    );
    Ok(worktree_path)
}

/// Create worktree for a session. Fetches the resolved integration base, then creates,
/// updates changeset with worktree, branch, repo_path. Returns the worktree path.
///
/// When no project-specific ref is available, the ref is resolved with
/// [`resolve_default_integration_base_ref`] (prefers `origin/master`, then `origin/main`, then
/// `origin/HEAD`).
pub fn setup_worktree_for_session(
    git: &GitProgram,
    plumbing: &dyn GitPlumbing,
    fs: &dyn tddy_fs_contract::Fs,
    repo_root: &Path,
    session_dir: &Path,
) -> Result<PathBuf, String> {
    setup_worktree_for_session_with_ssh_env(
        git,
        plumbing,
        fs,
        repo_root,
        session_dir,
        &GitRemoteSshEnv::ambient(),
    )
}

/// [`setup_worktree_for_session`] with a settled ssh environment.
pub fn setup_worktree_for_session_with_ssh_env(
    git: &GitProgram,
    plumbing: &dyn GitPlumbing,
    fs: &dyn tddy_fs_contract::Fs,
    repo_root: &Path,
    session_dir: &Path,
    ssh_env: &GitRemoteSshEnv,
) -> Result<PathBuf, String> {
    log::info!(
        "setup_worktree_for_session: repo_root={}",
        repo_root.display()
    );
    let integration_base_ref =
        plumbing.resolve_default_integration_base_ref_with_ssh_env(git, repo_root, ssh_env)?;
    setup_worktree_for_session_with_integration_base_impl(
        git,
        plumbing,
        fs,
        repo_root,
        session_dir,
        &integration_base_ref,
        ssh_env,
    )
}

/// Starts session worktree setup with an optional chain-PR base ref (`origin/...`).
///
/// When `optional_chain_base_ref` is `None`, behavior must match [`setup_worktree_for_session`]
/// (default integration base resolution). When `Some`, the worktree branch is created from that
/// ref after fetch, and the choice is persisted to `changeset.yaml` for resume.
///
/// When `optional_chain_base_ref` is `None`, resolves the default integration base (same as
/// [`setup_worktree_for_session`]), persists [`Changeset::effective_worktree_integration_base_ref`],
/// and leaves [`Changeset::worktree_integration_base_ref`] unset. When `Some`, validates and fetches
/// the multi-segment ref, creates the worktree from that tip, and persists both fields.
pub fn setup_worktree_for_session_with_optional_chain_base(
    git: &GitProgram,
    plumbing: &dyn GitPlumbing,
    fs: &dyn tddy_fs_contract::Fs,
    repo_root: &Path,
    session_dir: &Path,
    optional_chain_base_ref: Option<&str>,
) -> Result<PathBuf, String> {
    setup_worktree_for_session_with_optional_chain_base_impl(
        git,
        plumbing,
        fs,
        repo_root,
        session_dir,
        optional_chain_base_ref,
        &GitRemoteSshEnv::ambient(),
    )
}

/// [`setup_worktree_for_session_with_optional_chain_base`] with a settled ssh environment:
/// its fetches run through that environment's agent instead of the daemon's own.
pub fn setup_worktree_for_session_with_optional_chain_base_and_ssh_env(
    git: &GitProgram,
    plumbing: &dyn GitPlumbing,
    fs: &dyn tddy_fs_contract::Fs,
    repo_root: &Path,
    session_dir: &Path,
    optional_chain_base_ref: Option<&str>,
    ssh_env: &GitRemoteSshEnv,
) -> Result<PathBuf, String> {
    setup_worktree_for_session_with_optional_chain_base_impl(
        git,
        plumbing,
        fs,
        repo_root,
        session_dir,
        optional_chain_base_ref,
        ssh_env,
    )
}

fn setup_worktree_for_session_with_optional_chain_base_impl(
    git: &GitProgram,
    plumbing: &dyn GitPlumbing,
    fs: &dyn tddy_fs_contract::Fs,
    repo_root: &Path,
    session_dir: &Path,
    optional_chain_base_ref: Option<&str>,
    ssh_env: &GitRemoteSshEnv,
) -> Result<PathBuf, String> {
    log::info!(
        "setup_worktree_for_session_with_optional_chain_base: repo={} session_dir={} chain_opt_in={}",
        repo_root.display(),
        session_dir.display(),
        optional_chain_base_ref.is_some()
    );

    let (integration_base_ref, user_chain_ref): (String, Option<&str>) =
        match optional_chain_base_ref {
            None => {
                let resolved = plumbing
                    .resolve_default_integration_base_ref_with_ssh_env(git, repo_root, ssh_env)?;
                log::debug!(
                    "setup_worktree_for_session_with_optional_chain_base: no chain base; resolved effective ref={}",
                    resolved
                );
                (resolved, None)
            }
            Some(r) => {
                validate_chain_pr_integration_base_ref(r)?;
                log::info!(
                    "setup_worktree_for_session_with_optional_chain_base: user-selected chain base ref={}",
                    r
                );
                (r.to_string(), Some(r))
            }
        };

    let mut cs = read_changeset_on(fs, session_dir).map_err(|e| e.to_string())?;

    branch_worktree_intent::validate_workflow_branch_intent(&cs)?;

    if let Some(ref wf) = cs.workflow {
        if let Some(intent) = wf.branch_worktree_intent {
            match intent {
                BranchWorktreeIntent::NewBranchFromBase => {
                    let new_name = wf.new_branch_name.clone().ok_or_else(|| {
                        "workflow.new_branch_name required for new_branch_from_base".to_string()
                    })?;
                    let start = wf
                        .selected_integration_base_ref
                        .as_deref()
                        .unwrap_or(integration_base_ref.as_str());
                    log::info!(
                        "setup_worktree_for_session_with_optional_chain_base: intent=new_branch_from_base new_branch={} start_ref={}",
                        new_name,
                        start
                    );
                    plumbing.fetch_ref_for_workflow_with_ssh_env(git, repo_root, start, ssh_env)?;
                    let worktree_name = cs
                        .worktree_directory_basename()
                        .ok_or_else(|| "no worktree suggestion or name for worktree".to_string())?;
                    let (worktree_path, actual_branch) = plumbing.create_worktree_with_retry(
                        git,
                        fs,
                        repo_root,
                        &worktree_name,
                        &new_name,
                        Some(start),
                    )?;
                    cs.worktree = Some(worktree_path.to_string_lossy().to_string());
                    cs.branch = Some(actual_branch);
                    cs.repo_path = Some(worktree_path.to_string_lossy().to_string());
                    cs.effective_worktree_integration_base_ref = Some(integration_base_ref.clone());
                    cs.worktree_integration_base_ref = user_chain_ref.map(|s| s.to_string());
                    write_changeset_on(fs, session_dir, &cs).map_err(|e| e.to_string())?;
                    log::debug!(
                        "setup_worktree_for_session_with_optional_chain_base: worktree_path={} effective_base={}",
                        worktree_path.display(),
                        integration_base_ref
                    );
                    return Ok(worktree_path);
                }
                BranchWorktreeIntent::WorkOnSelectedBranch => {
                    // The request may name the branch the way a remote-branch picker does
                    // (`origin/<branch>`); the worktree has to be put on the *local* branch.
                    let branch_name = wf
                        .selected_branch_to_work_on
                        .as_deref()
                        .map(|b| local_branch_name(b).to_string())
                        .filter(|b| !b.is_empty())
                        .ok_or_else(|| {
                            "workflow.selected_branch_to_work_on required for work_on_selected_branch"
                                .to_string()
                        })?;
                    log::info!(
                        "setup_worktree_for_session_with_optional_chain_base: intent=work_on_selected_branch branch={}",
                        branch_name
                    );
                    // Same contract as the integration-base arm: fetch the selected branch first,
                    // survive a failed fetch only when the branch resolves locally. The chain
                    // base is not fetched here — the worktree is created from the branch.
                    plumbing.fetch_selected_branch_before_checkout_with_ssh_env(
                        git,
                        repo_root,
                        &integration_base_ref,
                        &branch_name,
                        ssh_env,
                    )?;
                    // A branch that exists only on `origin` — the state after the session that created
                    // it was deleted, or when it was pushed from another host — has no worktree here
                    // yet. That is not an error: `git worktree add` below creates the local tracking
                    // branch.
                    if let Some(existing) = plumbing.try_find_existing_worktree_for_branch_ref(
                        git,
                        repo_root,
                        &branch_name,
                    )? {
                        log::info!(
                            "setup_worktree_for_session_with_optional_chain_base: reusing existing worktree {} for {} (no new git worktree add)",
                            existing.display(),
                            branch_name
                        );
                        // A reused worktree is where the session runs, never the session's own:
                        // the daemon did not cut it, so no teardown of this session may remove it
                        // (`records_its_own_worktree` reads `changeset.worktree` as exactly the
                        // worktree the daemon cut).
                        cs.branch = Some(branch_name.clone());
                        cs.repo_path = Some(existing.to_string_lossy().to_string());
                        cs.effective_worktree_integration_base_ref =
                            Some(integration_base_ref.clone());
                        cs.worktree_integration_base_ref = user_chain_ref.map(|s| s.to_string());
                        write_changeset_on(fs, session_dir, &cs).map_err(|e| e.to_string())?;
                        return Ok(existing);
                    }
                    let worktree_name = cs
                        .worktree_directory_basename()
                        .ok_or_else(|| "no worktree suggestion or name for worktree".to_string())?;
                    let worktree_path = plumbing.add_worktree_for_existing_branch_on(
                        git,
                        fs,
                        repo_root,
                        &worktree_name,
                        &branch_name,
                    )?;
                    cs.worktree = Some(worktree_path.to_string_lossy().to_string());
                    cs.branch = Some(branch_name.clone());
                    cs.repo_path = Some(worktree_path.to_string_lossy().to_string());
                    cs.effective_worktree_integration_base_ref = Some(integration_base_ref.clone());
                    cs.worktree_integration_base_ref = user_chain_ref.map(|s| s.to_string());
                    write_changeset_on(fs, session_dir, &cs).map_err(|e| e.to_string())?;
                    log::debug!(
                        "setup_worktree_for_session_with_optional_chain_base: worktree_path={} effective_base={}",
                        worktree_path.display(),
                        integration_base_ref
                    );
                    return Ok(worktree_path);
                }
            }
        }
    }

    let branch = cs
        .branch_suggestion
        .clone()
        .or(cs.branch.clone())
        .or_else(|| {
            cs.name
                .as_ref()
                .map(|n| format!("feature/{}", slugify_for_branch(n)))
        })
        .ok_or("no branch suggestion or name for worktree")?;

    let worktree_name = cs
        .worktree_directory_basename()
        .ok_or_else(|| "no worktree suggestion or name for worktree".to_string())?;

    if user_chain_ref.is_some() {
        plumbing.fetch_chain_pr_integration_base_with_ssh_env(
            git,
            repo_root,
            &integration_base_ref,
            ssh_env,
        )?;
    } else {
        plumbing.fetch_integration_base_with_ssh_env(
            git,
            repo_root,
            &integration_base_ref,
            ssh_env,
        )?;
    }

    if let Some(existing) =
        plumbing.try_find_existing_worktree_for_branch_ref(git, repo_root, &branch)?
    {
        log::info!(
            "setup_worktree_for_session_with_optional_chain_base: reusing existing worktree {} for branch {} (no new git worktree add)",
            existing.display(),
            branch
        );
        // A reused worktree is where the session runs, never the session's own: the daemon did
        // not cut it, so no teardown of this session may remove it (`records_its_own_worktree`
        // reads `changeset.worktree` as exactly the worktree the daemon cut).
        cs.branch = Some(branch.clone());
        cs.repo_path = Some(existing.to_string_lossy().to_string());
        cs.effective_worktree_integration_base_ref = Some(integration_base_ref.clone());
        cs.worktree_integration_base_ref = user_chain_ref.map(|s| s.to_string());
        write_changeset_on(fs, session_dir, &cs).map_err(|e| e.to_string())?;
        return Ok(existing);
    }

    let (worktree_path, actual_branch) = plumbing.create_worktree_with_retry(
        git,
        fs,
        repo_root,
        &worktree_name,
        &branch,
        Some(integration_base_ref.as_str()),
    )?;

    cs.worktree = Some(worktree_path.to_string_lossy().to_string());
    cs.branch = Some(actual_branch);
    cs.repo_path = Some(worktree_path.to_string_lossy().to_string());
    cs.effective_worktree_integration_base_ref = Some(integration_base_ref.clone());
    cs.worktree_integration_base_ref = user_chain_ref.map(|s| s.to_string());

    write_changeset_on(fs, session_dir, &cs).map_err(|e| e.to_string())?;

    log::debug!(
        "setup_worktree_for_session_with_optional_chain_base: worktree_path={} effective_base={}",
        worktree_path.display(),
        integration_base_ref
    );
    Ok(worktree_path)
}
