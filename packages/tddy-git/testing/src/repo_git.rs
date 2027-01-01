//! [`RepoGit`]: the git of a host under test whose suite starts a session in a repository for
//! another reason than the cut itself. It runs the `git` of the [`GitProgram`] it is handed: the
//! fetch, the default base, the cut and reuse of a worktree, the base commit and the branch. It is
//! deliberately smaller than the daemon's `GitCli` (which a suite about the cut runs, in a
//! wiring-tests part), and every method it does not answer panics, as [`NoGitPlumbing`]'s do.

use std::path::{Path, PathBuf};
use std::process::Output;
use std::sync::Arc;

use async_trait::async_trait;
use tddy_git_contract::{
    session_home_worktree_path, BaseFreshness, CutBase, GitPlumbing, GitRemoteSshEnv,
    HomeWorktreeCut, HomeWorktreeError, HostGit, RefreshRefusal, RemoteCheckout,
    RemoteCheckoutError, RemoteWorktreeRequest, TargetCheckouts, UserShellGit, WorktreeInfo,
    CUT_BASE_BEHIND_ARGS, CUT_BASE_COMMIT_ARGS,
};
use tddy_git_exec_contract::GitProgram;
use tddy_remote_shell_contract::RemoteShell;

use crate::NoGitPlumbing;

/// The git ports of a host that runs `git` against a suite's own repository.
#[derive(Debug, Clone, Copy, Default)]
pub struct RepoGit;

/// The shared [`RepoGit`] as the git a session host is given.
pub fn repo_git() -> Arc<dyn HostGit> {
    Arc::new(RepoGit)
}

/// Run git in `dir`, answering its trimmed stdout, or its stderr when it fails.
fn run(git: &GitProgram, dir: &Path, args: &[&str]) -> Result<String, String> {
    let output = git
        .command()
        .args(args)
        .current_dir(dir)
        .output()
        .map_err(|e| format!("git {}: {e}", args.join(" ")))?;
    if !output.status.success() {
        return Err(format!(
            "git {} failed: {}",
            args.join(" "),
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
}

fn resolves(git: &GitProgram, repo: &Path, rev: &str) -> bool {
    run(git, repo, &["rev-parse", "--verify", "--quiet", rev]).is_ok()
}

/// Fetch the branch a `<remote>/<branch>` ref names. A ref whose first segment is no remote of
/// `repo` has nothing to fetch.
fn fetch(git: &GitProgram, repo: &Path, reference: &str) -> Result<(), String> {
    let Some((remote, branch)) = reference.split_once('/') else {
        return Ok(());
    };
    if !run(git, repo, &["remote"])?.lines().any(|r| r == remote) {
        return Ok(());
    }
    run(git, repo, &["fetch", remote, branch]).map(|_| ())
}

fn default_remote(git: &GitProgram, repo: &Path) -> Option<String> {
    let upstream = run(git, repo, &["rev-parse", "--abbrev-ref", "@{upstream}"]).ok()?;
    upstream
        .split_once('/')
        .map(|(remote, _)| remote.to_string())
}

fn default_base(git: &GitProgram, repo: &Path, preferred: Option<&str>) -> Result<String, String> {
    let remote = preferred
        .map(str::to_string)
        .or_else(|| default_remote(git, repo))
        .unwrap_or_else(|| "origin".to_string());
    run(git, repo, &["fetch", &remote])?;
    for branch in ["master", "main"] {
        let candidate = format!("{remote}/{branch}");
        if resolves(git, repo, &candidate) {
            return Ok(candidate);
        }
    }
    let head = format!("refs/remotes/{remote}/HEAD");
    run(git, repo, &["symbolic-ref", "-q", &head])?
        .strip_prefix("refs/remotes/")
        .map(str::to_string)
        .ok_or_else(|| format!("no default base ref for {remote}"))
}

/// Every worktree of `repo` with the branch it has checked out.
fn worktrees(git: &GitProgram, repo: &Path) -> Result<Vec<WorktreeInfo>, String> {
    let listing = run(git, repo, &["worktree", "list", "--porcelain"])?;
    let mut found: Vec<WorktreeInfo> = Vec::new();
    for line in listing.lines() {
        if let Some(path) = line.strip_prefix("worktree ") {
            found.push(WorktreeInfo {
                path: PathBuf::from(path),
                branch: None,
            });
        } else if let Some(branch) = line.strip_prefix("branch refs/heads/") {
            if let Some(last) = found.last_mut() {
                last.branch = Some(branch.to_string());
            }
        }
    }
    Ok(found)
}

fn existing_worktree(
    git: &GitProgram,
    repo: &Path,
    reference: &str,
) -> Result<Option<PathBuf>, String> {
    if !resolves(git, repo, reference) {
        return Ok(None);
    }
    let branch = run(git, repo, &["rev-parse", "--abbrev-ref", reference])?;
    Ok(worktrees(git, repo)?
        .into_iter()
        .find(|worktree| worktree.branch.as_deref() == Some(branch.as_str()))
        .map(|worktree| worktree.path))
}

/// `git worktree add <repo>/.worktrees/<name>` followed by `tail`.
fn add_worktree(
    git: &GitProgram,
    fs: &dyn tddy_fs_contract::Fs,
    repo: &Path,
    name: &str,
    tail: &[&str],
) -> Result<PathBuf, String> {
    let parent = repo.join(".worktrees");
    fs.create_dir_all(&parent)
        .map_err(|e| format!("create worktrees dir: {e}"))?;
    let path = parent.join(name);
    let path_arg = path.to_string_lossy().into_owned();
    let mut args = vec!["worktree", "add", path_arg.as_str()];
    args.extend_from_slice(tail);
    run(git, repo, &args)?;
    Ok(path.canonicalize().unwrap_or(path))
}

fn cut(
    git: &GitProgram,
    fs: &dyn tddy_fs_contract::Fs,
    repo: &Path,
    name: &str,
    branch: &str,
    start_point: Option<&str>,
) -> Result<PathBuf, String> {
    let mut tail = vec!["-b", branch];
    tail.extend(start_point);
    add_worktree(git, fs, repo, name, &tail)
}

#[async_trait]
impl UserShellGit for RepoGit {
    async fn detect_default_remote_name_via_shell(
        &self,
        shell: &dyn RemoteShell,
        repo_root: &Path,
    ) -> Result<Option<String>, String> {
        NoGitPlumbing
            .detect_default_remote_name_via_shell(shell, repo_root)
            .await
    }

    async fn list_recent_remote_branches_via_shell(
        &self,
        shell: &dyn RemoteShell,
        repo_root: &Path,
        remote: &str,
        limit: usize,
    ) -> Result<Vec<String>, String> {
        NoGitPlumbing
            .list_recent_remote_branches_via_shell(shell, repo_root, remote, limit)
            .await
    }

    async fn canonicalize_dir_via_shell(
        &self,
        shell: &dyn RemoteShell,
        path: &Path,
    ) -> Result<PathBuf, String> {
        NoGitPlumbing.canonicalize_dir_via_shell(shell, path).await
    }

    async fn check_repo_dir_exists(
        &self,
        shell: &dyn RemoteShell,
        repo_root: &Path,
    ) -> Result<bool, String> {
        NoGitPlumbing.check_repo_dir_exists(shell, repo_root).await
    }

    async fn resolve_default_base_ref_via_shell(
        &self,
        shell: &dyn RemoteShell,
        repo_root: &Path,
    ) -> Result<String, String> {
        NoGitPlumbing
            .resolve_default_base_ref_via_shell(shell, repo_root)
            .await
    }

    async fn fetch_ref_via_shell(
        &self,
        shell: &dyn RemoteShell,
        repo_root: &Path,
        ref_spec: &str,
    ) -> Result<(), String> {
        NoGitPlumbing
            .fetch_ref_via_shell(shell, repo_root, ref_spec)
            .await
    }

    async fn find_existing_worktree_for_branch_via_shell(
        &self,
        shell: &dyn RemoteShell,
        repo_root: &Path,
        branch: &str,
    ) -> Result<Option<PathBuf>, String> {
        NoGitPlumbing
            .find_existing_worktree_for_branch_via_shell(shell, repo_root, branch)
            .await
    }

    async fn create_worktree_via_shell(
        &self,
        shell: &dyn RemoteShell,
        repo_root: &Path,
        worktree_name: &str,
        branch: &str,
        base_ref: Option<&str>,
    ) -> Result<(PathBuf, String), String> {
        NoGitPlumbing
            .create_worktree_via_shell(shell, repo_root, worktree_name, branch, base_ref)
            .await
    }

    async fn add_worktree_for_existing_branch_via_shell(
        &self,
        shell: &dyn RemoteShell,
        repo_root: &Path,
        worktree_name: &str,
        branch: &str,
    ) -> Result<PathBuf, String> {
        NoGitPlumbing
            .add_worktree_for_existing_branch_via_shell(shell, repo_root, worktree_name, branch)
            .await
    }

    async fn ensure_home_worktree_via_shell(
        &self,
        shell: &dyn RemoteShell,
        repo_root: &Path,
        project_id: &str,
        session_id: &str,
        trunk_ref: &str,
    ) -> Result<PathBuf, String> {
        NoGitPlumbing
            .ensure_home_worktree_via_shell(shell, repo_root, project_id, session_id, trunk_ref)
            .await
    }

    async fn push_branch_via_shell(
        &self,
        shell: &dyn RemoteShell,
        worktree_path: &Path,
        remote: &str,
        branch: &str,
    ) -> Result<(), String> {
        NoGitPlumbing
            .push_branch_via_shell(shell, worktree_path, remote, branch)
            .await
    }

    async fn read_worktree_head_and_branch_via_shell(
        &self,
        shell: &dyn RemoteShell,
        worktree_path: &Path,
    ) -> Result<(String, String), String> {
        NoGitPlumbing
            .read_worktree_head_and_branch_via_shell(shell, worktree_path)
            .await
    }
}

#[async_trait]
impl TargetCheckouts for RepoGit {
    async fn setup_remote_worktree(
        &self,
        shell: &dyn RemoteShell,
        request: &RemoteWorktreeRequest,
    ) -> Result<RemoteCheckout, RemoteCheckoutError> {
        NoGitPlumbing.setup_remote_worktree(shell, request).await
    }
}

impl GitPlumbing for RepoGit {
    fn detect_default_remote_name(&self, git: &GitProgram, repo_root: &Path) -> Option<String> {
        default_remote(git, repo_root)
    }

    fn worktree_path_for_branch(
        &self,
        git: &GitProgram,
        repo_root: &Path,
        branch: &str,
    ) -> Option<PathBuf> {
        existing_worktree(git, repo_root, branch).ok().flatten()
    }

    fn checked_out_branch_name(
        &self,
        git: &GitProgram,
        worktree_dir: &Path,
    ) -> Result<Option<String>, String> {
        let name = run(git, worktree_dir, &["branch", "--show-current"])?;
        Ok(Some(name).filter(|name| !name.is_empty()))
    }

    fn run_remote_git(
        &self,
        git: &GitProgram,
        dir: &Path,
        args: &[&str],
        what: &str,
    ) -> Result<Output, String> {
        git.command()
            .args(args)
            .current_dir(dir)
            .output()
            .map_err(|e| format!("{what}: {e}"))
    }

    fn count_divergence(
        &self,
        git: &GitProgram,
        repo_root: &Path,
        base_sha: &str,
        head_sha: &str,
    ) -> Result<(u32, u32), String> {
        NoGitPlumbing.count_divergence(git, repo_root, base_sha, head_sha)
    }

    fn fetch_chain_pr_integration_base_with_ssh_env(
        &self,
        git: &GitProgram,
        repo_root: &Path,
        integration_base_ref: &str,
        _ssh_env: &GitRemoteSshEnv,
    ) -> Result<(), String> {
        fetch(git, repo_root, integration_base_ref)
    }

    fn fetch_integration_base(
        &self,
        git: &GitProgram,
        repo_root: &Path,
        integration_base_ref: &str,
    ) -> Result<(), String> {
        fetch(git, repo_root, integration_base_ref)
    }

    fn fetch_integration_base_with_ssh_env(
        &self,
        git: &GitProgram,
        repo_root: &Path,
        integration_base_ref: &str,
        _ssh_env: &GitRemoteSshEnv,
    ) -> Result<(), String> {
        fetch(git, repo_root, integration_base_ref)
    }

    fn fetch_origin_master_with_ssh_env(
        &self,
        git: &GitProgram,
        repo_root: &Path,
        _ssh_env: &GitRemoteSshEnv,
    ) -> Result<(), String> {
        fetch(git, repo_root, "origin/master")
    }

    fn fetch_ref_for_workflow_with_ssh_env(
        &self,
        git: &GitProgram,
        repo_root: &Path,
        start_ref: &str,
        _ssh_env: &GitRemoteSshEnv,
    ) -> Result<(), String> {
        fetch(git, repo_root, start_ref)
    }

    fn fetch_selected_branch_before_checkout_with_ssh_env(
        &self,
        git: &GitProgram,
        repo_root: &Path,
        integration_base_ref: &str,
        branch: &str,
        _ssh_env: &GitRemoteSshEnv,
    ) -> Result<(), String> {
        let remote = integration_base_ref
            .split_once('/')
            .map_or("origin", |(remote, _)| remote);
        match fetch(git, repo_root, &format!("{remote}/{branch}")) {
            Err(_) if resolves(git, repo_root, branch) => Ok(()),
            outcome => outcome,
        }
    }

    fn resolve_default_integration_base_ref(
        &self,
        git: &GitProgram,
        repo_root: &Path,
    ) -> Result<String, String> {
        default_base(git, repo_root, None)
    }

    fn resolve_default_integration_base_ref_with_ssh_env(
        &self,
        git: &GitProgram,
        repo_root: &Path,
        _ssh_env: &GitRemoteSshEnv,
    ) -> Result<String, String> {
        default_base(git, repo_root, None)
    }

    fn resolve_default_integration_base_ref_with_remote(
        &self,
        git: &GitProgram,
        repo_root: &Path,
        preferred_remote: Option<&str>,
    ) -> Result<String, String> {
        default_base(git, repo_root, preferred_remote)
    }

    fn resolve_default_integration_base_ref_with_remote_and_ssh_env(
        &self,
        git: &GitProgram,
        repo_root: &Path,
        preferred_remote: Option<&str>,
        _ssh_env: &GitRemoteSshEnv,
    ) -> Result<String, String> {
        default_base(git, repo_root, preferred_remote)
    }

    fn first_free_suffixed_branch_name(
        &self,
        git: &GitProgram,
        repo_root: &Path,
        branch: &str,
    ) -> String {
        let mut suffix = 1;
        loop {
            let candidate = format!("{branch}-{suffix}");
            if !resolves(git, repo_root, &format!("refs/heads/{candidate}")) {
                return candidate;
            }
            suffix += 1;
        }
    }

    fn remote_branch_ref_sha(
        &self,
        git: &GitProgram,
        repo_root: &Path,
        branch: &str,
    ) -> Option<String> {
        let remote = default_remote(git, repo_root).unwrap_or_else(|| "origin".to_string());
        let reference = format!("refs/remotes/{remote}/{branch}");
        run(
            git,
            repo_root,
            &["rev-parse", "--verify", "--quiet", &reference],
        )
        .ok()
    }

    fn list_recent_remote_branches(
        &self,
        git: &GitProgram,
        repo_root: &Path,
        remote: &str,
        limit: usize,
    ) -> Result<Vec<String>, String> {
        self.list_recent_remote_branches_skip(git, repo_root, remote, 0, limit)
    }

    fn list_recent_remote_branches_skip(
        &self,
        git: &GitProgram,
        repo_root: &Path,
        remote: &str,
        skip: usize,
        limit: usize,
    ) -> Result<Vec<String>, String> {
        // A suite's repository holds only well-formed refs, so none is filtered for its name.
        let listed = run(
            git,
            repo_root,
            &[
                "branch",
                "-r",
                "--sort=-committerdate",
                "--format=%(refname:short)",
            ],
        )?;
        let prefix = format!("{remote}/");
        let head = format!("{remote}/HEAD");
        Ok(listed
            .lines()
            .map(str::trim)
            .filter(|line| line.starts_with(&prefix) && *line != head)
            .skip(skip)
            .take(limit)
            .map(str::to_string)
            .collect())
    }

    fn push_new_branch_to_remote_with_ssh_env(
        &self,
        git: &GitProgram,
        worktree_dir: &Path,
        branch: &str,
        remote: &str,
        _ssh_env: &GitRemoteSshEnv,
    ) -> Result<(), String> {
        run(git, worktree_dir, &["push", "-u", remote, branch]).map(|_| ())
    }

    fn create_worktree_on(
        &self,
        git: &GitProgram,
        fs: &dyn tddy_fs_contract::Fs,
        repo_root: &Path,
        name: &str,
        branch: &str,
        start_point: Option<&str>,
    ) -> Result<PathBuf, String> {
        cut(git, fs, repo_root, name, branch, start_point)
    }

    fn create_worktree_with_retry(
        &self,
        git: &GitProgram,
        fs: &dyn tddy_fs_contract::Fs,
        repo_root: &Path,
        name: &str,
        branch: &str,
        start_point: Option<&str>,
    ) -> Result<(PathBuf, String), String> {
        if !resolves(git, repo_root, &format!("refs/heads/{branch}")) {
            return cut(git, fs, repo_root, name, branch, start_point)
                .map(|path| (path, branch.to_string()));
        }
        let suffixed = self.first_free_suffixed_branch_name(git, repo_root, branch);
        let suffixed_name = format!("{name}{}", &suffixed[branch.len()..]);
        cut(git, fs, repo_root, &suffixed_name, &suffixed, start_point).map(|path| (path, suffixed))
    }

    fn add_worktree_for_existing_branch_on(
        &self,
        git: &GitProgram,
        fs: &dyn tddy_fs_contract::Fs,
        repo_root: &Path,
        name: &str,
        branch: &str,
    ) -> Result<PathBuf, String> {
        add_worktree(git, fs, repo_root, name, &["--force", branch])
    }

    fn try_find_existing_worktree_for_branch_ref(
        &self,
        git: &GitProgram,
        repo_root: &Path,
        branch_ref: &str,
    ) -> Result<Option<PathBuf>, String> {
        existing_worktree(git, repo_root, branch_ref)
    }

    fn remove_worktree_on(
        &self,
        git: &GitProgram,
        _fs: &dyn tddy_fs_contract::Fs,
        repo_root: &Path,
        worktree_path: &Path,
    ) -> Result<(), String> {
        let path = worktree_path.to_string_lossy();
        run(git, repo_root, &["worktree", "remove", "--force", &path]).map(|_| ())
    }

    fn list_worktrees(
        &self,
        git: &GitProgram,
        repo_root: &Path,
    ) -> Result<Vec<WorktreeInfo>, String> {
        worktrees(git, repo_root)
    }

    fn ensure_session_home_worktree(
        &self,
        git: &GitProgram,
        fs: &dyn tddy_fs_contract::Fs,
        cut: HomeWorktreeCut<'_>,
    ) -> Result<PathBuf, HomeWorktreeError> {
        let home = session_home_worktree_path(cut.worktrees_root, cut.project_id, cut.session_id);
        if fs.exists(&home) {
            return Ok(home);
        }
        fetch(git, cut.main_repo, cut.main_branch_ref).map_err(HomeWorktreeError::Git)?;
        if let Some(parent) = home.parent() {
            fs.create_dir_all(parent)
                .map_err(|e| HomeWorktreeError::Git(e.to_string()))?;
        }
        let home_arg = home.to_string_lossy();
        run(
            git,
            cut.main_repo,
            &[
                "worktree",
                "add",
                "--detach",
                &home_arg,
                cut.main_branch_ref,
            ],
        )
        .map_err(HomeWorktreeError::Git)?;
        Ok(home)
    }

    fn fast_forward_home_worktree(
        &self,
        git: &GitProgram,
        home: &Path,
        main_branch_ref: &str,
    ) -> Result<(), HomeWorktreeError> {
        fetch(git, home, main_branch_ref).map_err(HomeWorktreeError::Git)?;
        run(git, home, &["merge", "--ff-only", main_branch_ref])
            .map(|_| ())
            .map_err(HomeWorktreeError::Git)
    }

    fn cut_base(&self, git: &GitProgram, worktree: &Path) -> Result<CutBase, String> {
        let commit = run(git, worktree, &CUT_BASE_COMMIT_ARGS)?;
        let behind = match run(git, worktree, &CUT_BASE_BEHIND_ARGS) {
            Ok(count) => count
                .parse()
                .map_err(|_| format!("unreadable behind count: {count}"))?,
            Err(_no_upstream) => 0,
        };
        Ok(CutBase { commit, behind })
    }

    fn branch_of_worktree(&self, git: &GitProgram, worktree: &Path) -> Result<String, String> {
        run(git, worktree, &["rev-parse", "--abbrev-ref", "HEAD"])
    }

    fn base_freshness(
        &self,
        git: &GitProgram,
        home: &Path,
        trunk_ref: &str,
    ) -> Result<BaseFreshness, String> {
        NoGitPlumbing.base_freshness(git, home, trunk_ref)
    }

    fn refresh_home(
        &self,
        git: &GitProgram,
        home: &Path,
        trunk_ref: &str,
    ) -> Result<BaseFreshness, RefreshRefusal> {
        NoGitPlumbing.refresh_home(git, home, trunk_ref)
    }
}
