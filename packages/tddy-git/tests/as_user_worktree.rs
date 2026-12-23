//! Shell-backed local-repository worktree contract (`#supervised-rpi5 4/5`):
//! every git and filesystem check runs through `RemoteShell` (simulating `OsUserShell`) so an
//! unprivileged daemon never touches `os_user`'s repository directly.

use std::path::Path;
use std::process::Command;

use async_trait::async_trait;
use tddy_git::as_user_worktree::{
    check_repo_dir_exists, create_worktree_via_shell, find_existing_worktree_for_branch_via_shell,
    read_worktree_head_and_branch_via_shell, resolve_default_base_ref_via_shell,
};
use tddy_remote_shell::{
    ExecOutput, ExecRequest, RemoteShell, RemoteShellError, ShellAddress, StreamedExec,
};

/// A minimal local `/bin/sh -c` `RemoteShell` used to exercise `as_user_worktree` end-to-end
/// against a real temporary git repository.
struct LocalPosixShell;

#[async_trait]
impl RemoteShell for LocalPosixShell {
    fn address(&self) -> ShellAddress {
        ShellAddress::new("local-sh", "test")
    }

    async fn exec(&self, request: ExecRequest) -> Result<ExecOutput, RemoteShellError> {
        let out = Command::new("/bin/sh")
            .args(["-c", &request.command])
            .output()
            .map_err(|e| RemoteShellError::Spawn(e.to_string()))?;
        Ok(ExecOutput {
            status: out.status.code().unwrap_or(-1),
            stdout: out.stdout,
            stderr: out.stderr,
        })
    }

    async fn exec_streamed(&self, _command: &str) -> Result<StreamedExec, RemoteShellError> {
        Err(RemoteShellError::Spawn("unused".to_string()))
    }

    fn interactive(&self, command: &str) -> tddy_remote_shell::InteractiveCommand {
        tddy_remote_shell::InteractiveCommand {
            argv: vec![
                std::ffi::OsString::from("/bin/sh"),
                std::ffi::OsString::from("-c"),
                std::ffi::OsString::from(command),
            ],
            env: Vec::new(),
            exit: tddy_remote_shell::InteractiveExit::ClientStatus,
        }
    }
}

fn run_git(dir: &Path, args: &[&str]) {
    let out = tddy_workspace_bins::git_stub::command()
        .current_dir(dir)
        .args(args)
        .output()
        .expect("run git");
    assert!(
        out.status.success(),
        "git {:?} failed: {}",
        args,
        String::from_utf8_lossy(&out.stderr)
    );
}

fn init_repo_with_origin(root: &Path) {
    let bare = root.join("origin.git");
    let repo = root.join("repo");
    std::fs::create_dir_all(&bare).expect("mkdir bare");
    std::fs::create_dir_all(&repo).expect("mkdir repo");
    run_git(&bare, &["init", "--bare", "--initial-branch=master"]);
    run_git(&repo, &["init", "--initial-branch=master"]);
    run_git(&repo, &["config", "user.email", "test@example.com"]);
    run_git(&repo, &["config", "user.name", "Test User"]);
    std::fs::write(repo.join("README.md"), "hello\n").expect("write readme");
    run_git(&repo, &["add", "README.md"]);
    run_git(&repo, &["commit", "-m", "initial"]);
    run_git(&repo, &["remote", "add", "origin", bare.to_str().unwrap()]);
    run_git(&repo, &["push", "-u", "origin", "master"]);
}

struct TempDirGuard(std::path::PathBuf);

impl TempDirGuard {
    fn new(prefix: &str) -> Self {
        let dir = std::env::temp_dir().join(format!(
            "tddy-{prefix}-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).expect("create temp dir");
        Self(dir)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDirGuard {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[tokio::test]
async fn as_user_worktree_lifecycle_checks_repo_cuts_worktree_and_reads_head_through_remote_shell()
{
    // TODO(#bazel-rust-2 git-stub-remotes): moves to the stub
    let _host_git = tddy_workspace_bins::git_stub::host_git_until("git-stub-remotes");
    // Given a real git repo with an `origin/master` remote, accessed only through `RemoteShell`
    let scratch = TempDirGuard::new("as-user-wt");
    init_repo_with_origin(scratch.path());
    let repo = scratch.path().join("repo");
    let shell = LocalPosixShell;

    // When checking existence, resolving default base, creating a worktree, finding it, and
    // reading its HEAD + branch
    let exists = check_repo_dir_exists(&shell, &repo)
        .await
        .expect("repo check succeeds");
    assert!(exists, "existing repo directory must report true");

    let base_ref = resolve_default_base_ref_via_shell(&shell, &repo)
        .await
        .expect("default base ref resolves");
    assert_eq!(base_ref, "origin/master");

    let (wt_path, actual_branch) = create_worktree_via_shell(
        &shell,
        &repo,
        "session-1",
        "feature/rpi5-worktree",
        Some(&base_ref),
    )
    .await
    .expect("worktree creation succeeds");
    assert_eq!(actual_branch, "feature/rpi5-worktree");

    let found = find_existing_worktree_for_branch_via_shell(&shell, &repo, &actual_branch)
        .await
        .expect("worktree lookup succeeds");
    assert_eq!(found, Some(wt_path.clone()));

    let (head_sha, branch) = read_worktree_head_and_branch_via_shell(&shell, &wt_path)
        .await
        .expect("head and branch read succeeds");
    assert_eq!(head_sha.len(), 40);
    assert_eq!(branch, "feature/rpi5-worktree");
}
