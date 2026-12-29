//! Shared test helpers for `tddy-worktree-service`.
//!
//! The same two constants and the same shape as `tddy_daemon::test_util`, so a test that moved here
//! with its handler reads identically to the one it was. It is a second copy rather than a shared
//! one because `tddy-daemon` depends on this crate and not the other way round, and a test-only
//! dependency back would make the graph cyclic for a `TEST_TOKEN`.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use tddy_git_exec_contract::GitProgram;

use tddy_daemon_kernel_api::api::SessionUserResolver;
use tddy_daemon_kernel_api::api::UserDirs;
use tddy_daemon_kernel_config::DaemonConfig;
use tddy_fs_contract::Fs as _;

use crate::service::WorktreeServiceImpl;

/// Token accepted by [`test_service`] as a valid session token.
pub const TEST_TOKEN: &str = "valid-token";
/// GitHub user returned for [`TEST_TOKEN`].
pub const TEST_USER: &str = "testuser";

/// A config mapping [`TEST_USER`] onto `os_user`.
///
/// The OS user is a parameter rather than a constant because half these tests run as whoever is
/// running them: a worktree is a directory the daemon reads as *that* user, so a fixed name would
/// make every filesystem assertion a test of the CI account's existence.
pub fn test_config_for_os_user(os_user: &str) -> DaemonConfig {
    let dir = tempfile::tempdir().expect("create temp dir for test config");
    let path = dir.path().join("config.yaml");
    // The config is read once, here, so it needs no disk: an in-memory tree at the same paths.
    let fs = tddy_fs_mem::MemFs::new();
    fs.create_dir_all(dir.path())
        .expect("create the test config directory");
    fs.write(&path, b"").expect("write test config");
    fs.write(
        &dir.path().join("users.yaml"),
        format!("- github_user: \"{TEST_USER}\"\n  os_user: \"{os_user}\"\n").as_bytes(),
    )
    .expect("write test users");
    DaemonConfig::load_on(&fs, &path).expect("load test config")
}

/// The standard test token resolver: [`TEST_TOKEN`] is [`TEST_USER`], everything else is nobody.
pub fn test_user_resolver() -> SessionUserResolver {
    Arc::new(|token| {
        if token == TEST_TOKEN {
            Some(TEST_USER.to_string())
        } else {
            None
        }
    })
}

/// The user-dir layout the tests hand the service: the config dir is the single source of truth,
/// exactly as the kernel's real resolver answers (`#flat-ports` p10); the per-user fallbacks the
/// tests never exercise come back empty.
pub struct TestDataDir;

impl TestDataDir {
    /// The projects dir the service resolves for `os_user`: `config_dir/projects`.
    pub fn projects_path_for_user(
        &self,
        _os_user: &str,
        config_dir: Option<&Path>,
    ) -> Option<PathBuf> {
        config_dir.map(|d| d.join("projects"))
    }
}

impl UserDirs for TestDataDir {
    fn sessions_base_for_user(&self, _os_user: &str, config_dir: Option<&Path>) -> Option<PathBuf> {
        config_dir.map(|d| d.to_path_buf())
    }

    fn projects_path_for_user(&self, _os_user: &str, config_dir: Option<&Path>) -> Option<PathBuf> {
        config_dir.map(|d| d.join("projects"))
    }

    fn repos_base_for_user(&self, _os_user: &str, _repos_base_path: &str) -> Option<PathBuf> {
        None
    }
}

/// A [`GitPlumbing`] for service tests that never restore a session worktree: every method
/// fails loudly, so a suite that starts exercising one must inject the real plumbing instead.
pub fn test_plumbing() -> Arc<dyn tddy_git_api::api::GitPlumbing> {
    #[derive(Debug)]
    struct UnconfiguredPlumbing;
    impl tddy_git_api::api::GitPlumbing for UnconfiguredPlumbing {
        fn detect_default_remote_name(
            &self,
            _git: &tddy_git_exec_contract::GitProgram,
            _repo_root: &std::path::Path,
        ) -> Option<String> {
            unimplemented!("test plumbing not configured")
        }
        fn worktree_path_for_branch(
            &self,
            _git: &tddy_git_exec_contract::GitProgram,
            _repo_root: &std::path::Path,
            _branch: &str,
        ) -> Option<std::path::PathBuf> {
            unimplemented!("test plumbing not configured")
        }
        fn checked_out_branch_name(
            &self,
            _git: &tddy_git_exec_contract::GitProgram,
            _worktree_dir: &std::path::Path,
        ) -> Result<Option<String>, String> {
            unimplemented!("test plumbing not configured")
        }
        fn run_remote_git(
            &self,
            _git: &tddy_git_exec_contract::GitProgram,
            _dir: &std::path::Path,
            _args: &[&str],
            _what: &str,
        ) -> Result<std::process::Output, String> {
            unimplemented!("test plumbing not configured")
        }
        fn count_divergence(
            &self,
            _git: &tddy_git_exec_contract::GitProgram,
            _repo_root: &std::path::Path,
            _base_sha: &str,
            _head_sha: &str,
        ) -> Result<(u32, u32), String> {
            unimplemented!("test plumbing not configured")
        }
        fn fetch_chain_pr_integration_base_with_ssh_env(
            &self,
            _git: &tddy_git_exec_contract::GitProgram,
            _repo_root: &std::path::Path,
            _integration_base_ref: &str,
            _ssh_env: &tddy_git_api::api::GitRemoteSshEnv,
        ) -> Result<(), String> {
            unimplemented!("test plumbing not configured")
        }
        fn fetch_integration_base(
            &self,
            _git: &tddy_git_exec_contract::GitProgram,
            _repo_root: &std::path::Path,
            _integration_base_ref: &str,
        ) -> Result<(), String> {
            unimplemented!("test plumbing not configured")
        }
        fn fetch_integration_base_with_ssh_env(
            &self,
            _git: &tddy_git_exec_contract::GitProgram,
            _repo_root: &std::path::Path,
            _integration_base_ref: &str,
            _ssh_env: &tddy_git_api::api::GitRemoteSshEnv,
        ) -> Result<(), String> {
            unimplemented!("test plumbing not configured")
        }
        fn fetch_origin_master_with_ssh_env(
            &self,
            _git: &tddy_git_exec_contract::GitProgram,
            _repo_root: &std::path::Path,
            _ssh_env: &tddy_git_api::api::GitRemoteSshEnv,
        ) -> Result<(), String> {
            unimplemented!("test plumbing not configured")
        }
        fn fetch_ref_for_workflow_with_ssh_env(
            &self,
            _git: &tddy_git_exec_contract::GitProgram,
            _repo_root: &std::path::Path,
            _start_ref: &str,
            _ssh_env: &tddy_git_api::api::GitRemoteSshEnv,
        ) -> Result<(), String> {
            unimplemented!("test plumbing not configured")
        }
        fn fetch_selected_branch_before_checkout_with_ssh_env(
            &self,
            _git: &tddy_git_exec_contract::GitProgram,
            _repo_root: &std::path::Path,
            _integration_base_ref: &str,
            _branch: &str,
            _ssh_env: &tddy_git_api::api::GitRemoteSshEnv,
        ) -> Result<(), String> {
            unimplemented!("test plumbing not configured")
        }
        fn resolve_default_integration_base_ref(
            &self,
            _git: &tddy_git_exec_contract::GitProgram,
            _repo_root: &std::path::Path,
        ) -> Result<String, String> {
            unimplemented!("test plumbing not configured")
        }
        fn resolve_default_integration_base_ref_with_ssh_env(
            &self,
            _git: &tddy_git_exec_contract::GitProgram,
            _repo_root: &std::path::Path,
            _ssh_env: &tddy_git_api::api::GitRemoteSshEnv,
        ) -> Result<String, String> {
            unimplemented!("test plumbing not configured")
        }
        fn resolve_default_integration_base_ref_with_remote(
            &self,
            _git: &tddy_git_exec_contract::GitProgram,
            _repo_root: &std::path::Path,
            _preferred_remote: Option<&str>,
        ) -> Result<String, String> {
            unimplemented!("test plumbing not configured")
        }
        fn resolve_default_integration_base_ref_with_remote_and_ssh_env(
            &self,
            _git: &tddy_git_exec_contract::GitProgram,
            _repo_root: &std::path::Path,
            _preferred_remote: Option<&str>,
            _ssh_env: &tddy_git_api::api::GitRemoteSshEnv,
        ) -> Result<String, String> {
            unimplemented!("test plumbing not configured")
        }
        fn first_free_suffixed_branch_name(
            &self,
            _git: &tddy_git_exec_contract::GitProgram,
            _repo_root: &std::path::Path,
            _branch: &str,
        ) -> String {
            unimplemented!("test plumbing not configured")
        }
        fn remote_branch_ref_sha(
            &self,
            _git: &tddy_git_exec_contract::GitProgram,
            _repo_root: &std::path::Path,
            _branch: &str,
        ) -> Option<String> {
            unimplemented!("test plumbing not configured")
        }
        fn list_recent_remote_branches(
            &self,
            _git: &tddy_git_exec_contract::GitProgram,
            _repo_root: &std::path::Path,
            _remote: &str,
            _limit: usize,
        ) -> Result<Vec<String>, String> {
            unimplemented!("test plumbing not configured")
        }
        fn list_recent_remote_branches_skip(
            &self,
            _git: &tddy_git_exec_contract::GitProgram,
            _repo_root: &std::path::Path,
            _remote: &str,
            _skip: usize,
            _limit: usize,
        ) -> Result<Vec<String>, String> {
            unimplemented!("test plumbing not configured")
        }
        fn push_new_branch_to_remote_with_ssh_env(
            &self,
            _git: &tddy_git_exec_contract::GitProgram,
            _worktree_dir: &std::path::Path,
            _branch: &str,
            _remote: &str,
            _ssh_env: &tddy_git_api::api::GitRemoteSshEnv,
        ) -> Result<(), String> {
            unimplemented!("test plumbing not configured")
        }
        fn create_worktree_on(
            &self,
            _git: &tddy_git_exec_contract::GitProgram,
            _fs: &dyn tddy_fs_contract::Fs,
            _repo_root: &std::path::Path,
            _name: &str,
            _branch: &str,
            _start_point: Option<&str>,
        ) -> Result<std::path::PathBuf, String> {
            unimplemented!("test plumbing not configured")
        }
        fn create_worktree_with_retry(
            &self,
            _git: &tddy_git_exec_contract::GitProgram,
            _fs: &dyn tddy_fs_contract::Fs,
            _repo_root: &std::path::Path,
            _name: &str,
            _branch: &str,
            _start_point: Option<&str>,
        ) -> Result<(std::path::PathBuf, String), String> {
            unimplemented!("test plumbing not configured")
        }
        fn add_worktree_for_existing_branch_on(
            &self,
            _git: &tddy_git_exec_contract::GitProgram,
            _fs: &dyn tddy_fs_contract::Fs,
            _repo_root: &std::path::Path,
            _name: &str,
            _branch: &str,
        ) -> Result<std::path::PathBuf, String> {
            unimplemented!("test plumbing not configured")
        }
        fn try_find_existing_worktree_for_branch_ref(
            &self,
            _git: &tddy_git_exec_contract::GitProgram,
            _repo_root: &std::path::Path,
            _branch_ref: &str,
        ) -> Result<Option<std::path::PathBuf>, String> {
            unimplemented!("test plumbing not configured")
        }
        fn remove_worktree_on(
            &self,
            _git: &tddy_git_exec_contract::GitProgram,
            _fs: &dyn tddy_fs_contract::Fs,
            _repo_root: &std::path::Path,
            _worktree_path: &std::path::Path,
        ) -> Result<(), String> {
            unimplemented!("test plumbing not configured")
        }
        fn list_worktrees(
            &self,
            _git: &tddy_git_exec_contract::GitProgram,
            _repo_root: &std::path::Path,
        ) -> Result<Vec<tddy_git_api::api::WorktreeInfo>, String> {
            unimplemented!("test plumbing not configured")
        }
    }
    Arc::new(UnconfiguredPlumbing)
}

/// A [`WorktreeServiceImpl`] rooted at `tddy_data_dir`, serving `os_user`.
pub fn test_service(
    git: GitProgram,
    tddy_data_dir: PathBuf,
    os_user: &str,
    fs: Arc<dyn tddy_fs_contract::Fs>,
    projects: Arc<dyn tddy_projects_api::api::ProjectStore>,
) -> WorktreeServiceImpl {
    WorktreeServiceImpl::new(
        git,
        test_plumbing(),
        test_config_for_os_user(os_user),
        tddy_data_dir,
        test_user_resolver(),
        crate::WorktreeHostPorts {
            fs,
            projects,
            user_dirs: Arc::new(TestDataDir),
        },
        "test-daemon".to_string(),
    )
}

/// The OS user the process is running as — whose home the git fixtures are actually written under.
pub fn current_os_user() -> String {
    std::env::var("USER").unwrap_or_else(|_| "root".to_string())
}

/// Skip-proofing for the git-backed suites: a missing `git` fails loudly rather than silently
/// passing a test that never cut a worktree.
pub fn require_git(git: &GitProgram) {
    let ok = git
        .command()
        .arg("--version")
        .status()
        .map(|s| s.success())
        .unwrap_or(false);
    assert!(ok, "git must be installed to run the worktree suites");
}

/// A path's parent, or the path itself at the filesystem root.
pub fn parent_or_self(path: &Path) -> &Path {
    path.parent().unwrap_or(path)
}
