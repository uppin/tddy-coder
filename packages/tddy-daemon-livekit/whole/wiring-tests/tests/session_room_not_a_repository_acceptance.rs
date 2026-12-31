//! A session room's local checkout that exists but is not a git checkout is told apart before any
//! git runs, so the room stops shelling out to git on it every tick.
//!
//! Real directories and real git, as in `worktree_activity.rs`: what `.git` holds after a worktree
//! is pruned is git's behaviour, and a fake would only test the fake.

use std::path::{Path, PathBuf};
use std::time::Duration;

use tddy_daemon_livekit::checkout_probe::{probe_checkout, CheckoutProbe};
use tddy_daemon_livekit::session_room::{LocalCheckout, Measurement, WorktreeSource};
use tddy_fs_testing::DiskFs;

const GIT_TIMEOUT: Duration = Duration::from_secs(5);

fn git(dir: &Path, args: &[&str]) {
    let output = tddy_workspace_bins::git_stub::command()
        .args(args)
        .current_dir(dir)
        .env("GIT_AUTHOR_NAME", "Test")
        .env("GIT_AUTHOR_EMAIL", "t@t.com")
        .env("GIT_COMMITTER_NAME", "Test")
        .env("GIT_COMMITTER_EMAIL", "t@t.com")
        .output()
        .expect("git must be on PATH");
    assert!(
        output.status.success(),
        "git {args:?} failed in {dir:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
}

/// A repository on `main` with one commit, inside a temp dir of its own.
fn a_repository(root: &Path) -> PathBuf {
    let repo = root.join("repo");
    std::fs::create_dir_all(&repo).expect("the repo dir");
    git(&repo, &["init", "-b", "main"]);
    std::fs::write(repo.join("tracked.txt"), "one\n").expect("seed");
    git(&repo, &["add", "tracked.txt"]);
    git(&repo, &["commit", "-m", "seed"]);
    repo
}

/// A project-home worktree of `repo` whose `.git/worktrees/<name>` was pruned while its directory
/// survived — the state the 2026-12-04 Desktop log showed under `.worktrees/<id>/homes/<id>`.
fn a_home_worktree_whose_gitdir_was_pruned(root: &Path, repo: &Path) -> (PathBuf, PathBuf) {
    let home = root.join("homes").join("01a2-home-session");
    git(
        repo,
        &["worktree", "add", "--detach", home.to_str().unwrap()],
    );
    let gitdir = repo
        .join(".git")
        .join("worktrees")
        .join("01a2-home-session");
    std::fs::remove_dir_all(&gitdir).expect("prune the worktree's gitdir");
    (home, gitdir)
}

fn a_local_checkout_of(dir: &Path, session_dir: &Path) -> LocalCheckout {
    LocalCheckout::new(
        tddy_workspace_bins::git_stub::git_program(),
        tddy_fs_testing::disk_fs(),
        std::sync::Arc::new(tddy_worktree_service::host_worktrees::GitHostWorktrees),
        dir.to_path_buf(),
        session_dir.to_path_buf(),
        GIT_TIMEOUT,
    )
}

fn not_a_repository_reason(measurement: Measurement) -> Option<String> {
    match measurement {
        Measurement::NotARepository { reason } => Some(reason),
        _ => None,
    }
}

#[tokio::test]
async fn a_plain_directory_is_measured_as_not_a_repository() {
    // Given
    let root = tempfile::tempdir().expect("tempdir");
    let plain = root.path().join("not-a-repo");
    std::fs::create_dir_all(&plain).expect("the dir");

    // When
    let measured = a_local_checkout_of(&plain, root.path()).measure().await;

    // Then
    assert!(
        not_a_repository_reason(measured).is_some(),
        "a directory with no .git is not a repository"
    );
}

#[tokio::test]
async fn a_worktree_whose_gitdir_was_pruned_is_not_a_repository_and_the_reason_names_the_gitdir() {
    // Given
    let root = tempfile::tempdir().expect("tempdir");
    let repo = a_repository(root.path());
    let (home, gitdir) = a_home_worktree_whose_gitdir_was_pruned(root.path(), &repo);

    // When
    let measured = a_local_checkout_of(&home, root.path()).measure().await;

    // Then
    let reason = not_a_repository_reason(measured).expect("a pruned worktree is not a repository");
    assert!(
        reason.contains(gitdir.file_name().unwrap().to_str().unwrap()),
        "the reason names the missing gitdir: {reason}"
    );
}

#[tokio::test]
async fn a_real_repository_is_still_measured() {
    // Given
    let root = tempfile::tempdir().expect("tempdir");
    let repo = a_repository(root.path());

    // When
    let measured = a_local_checkout_of(&repo, root.path()).measure().await;

    // Then
    let Measurement::Taken(measured) = measured else {
        panic!("a repository is measured");
    };
    assert_eq!(measured.snapshot.branch, "main");
}

#[test]
fn a_directory_without_dot_git_probes_as_having_no_git_dir() {
    // Given
    let root = tempfile::tempdir().expect("tempdir");

    // When
    let probe = probe_checkout(&DiskFs, root.path());

    // Then
    assert_eq!(probe, CheckoutProbe::NoGitDir);
}

#[test]
fn a_gitdir_file_naming_a_missing_directory_probes_as_that_missing_gitdir() {
    // Given
    let root = tempfile::tempdir().expect("tempdir");
    let repo = a_repository(root.path());
    let (home, _gitdir) = a_home_worktree_whose_gitdir_was_pruned(root.path(), &repo);

    // When
    let probe = probe_checkout(&DiskFs, &home);

    // Then — compared by its tail: the temp dir's absolute spelling differs by platform
    // (`/var` is a symlink to `/private/var` on macOS), and git writes the resolved one.
    let named = match probe {
        CheckoutProbe::MissingGitDir(gitdir) => {
            Some(gitdir.ends_with(".git/worktrees/01a2-home-session"))
        }
        _ => None,
    };
    assert_eq!(named, Some(true), "the probe names the pruned gitdir");
}

#[test]
fn a_linked_worktree_with_its_gitdir_present_probes_as_a_repository() {
    // Given
    let root = tempfile::tempdir().expect("tempdir");
    let repo = a_repository(root.path());
    let home = root.path().join("homes").join("live");
    git(
        &repo,
        &["worktree", "add", "--detach", home.to_str().unwrap()],
    );

    // When
    let probe = probe_checkout(&DiskFs, &home);

    // Then
    assert_eq!(probe, CheckoutProbe::Repository);
}
