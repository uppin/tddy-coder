//! Test helpers over the git this crate resolves (behind the `testing` feature).

use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

/// Create a unique temp directory with an initialized git repository.
///
/// Runs `git init`, creates an initial commit on `master`, and adds `origin` pointing to itself.
/// Required for workflow steps that create worktrees.
pub fn temp_dir_with_git_repo(label: &str) -> PathBuf {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let base = std::env::temp_dir().join(format!(
        "tddy-test-git-{}-{}-{}",
        label,
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = std::fs::remove_dir_all(&base);
    let repo = base.join("repo");
    std::fs::create_dir_all(&repo).expect("create repo dir");

    let run = |args: &[&str]| {
        let out = crate::git_command()
            .expect("TDDY_GIT_BIN names a usable git")
            .args(args)
            .current_dir(&repo)
            .output()
            .expect("git command");
        assert!(out.status.success(), "git {:?} failed: {:?}", args, out);
    };
    run(&["init"]);
    run(&["config", "user.email", "test@test.com"]);
    run(&["config", "user.name", "Test"]);
    std::fs::write(repo.join("README"), "initial").expect("write README");
    run(&["add", "README"]);
    run(&["commit", "-m", "initial"]);
    run(&["branch", "-M", "master"]);
    run(&[
        "remote",
        "add",
        "origin",
        repo.to_str().expect("utf-8 path"),
    ]);
    run(&["push", "-u", "origin", "master"]);

    repo
}
