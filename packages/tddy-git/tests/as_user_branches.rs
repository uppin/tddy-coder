//! Branch listing, default-remote detection, and directory canonicalization through a
//! `RemoteShell` (used by `OsUserShell` on supervised hosts so git runs as the session's OS user).

use std::path::{Path, PathBuf};

use pretty_assertions::assert_eq;
use tddy_git::as_user_branches::{
    canonicalize_dir_via_shell, detect_default_remote_name_via_shell,
    list_recent_remote_branches_via_shell,
};
use tddy_remote_shell_testing::{ExecOutput, InMemoryShell};

const REPO: &str = "/home/alice/repos/app";

#[tokio::test]
async fn detects_upstream_remote_name_through_the_users_shell() {
    // Given — the user's repo tracks upstream/master
    let shell = InMemoryShell::new("alice");
    shell.answers(
        format!("git -C '{REPO}' rev-parse --abbrev-ref '@{{upstream}}'"),
        ExecOutput::succeeded("upstream/master\n"),
    );

    // When
    let detected = detect_default_remote_name_via_shell(&shell, Path::new(REPO))
        .await
        .expect("remote detection succeeds");

    // Then
    assert_eq!(detected.as_deref(), Some("upstream"));
}

#[tokio::test]
async fn returns_none_when_upstream_command_exits_nonzero_on_detached_head() {
    // Given — detached HEAD with no upstream
    let shell = InMemoryShell::new("alice");
    shell.answers(
        format!("git -C '{REPO}' rev-parse --abbrev-ref '@{{upstream}}'"),
        ExecOutput::exited(128, "fatal: HEAD does not point to a branch"),
    );

    // When
    let detected = detect_default_remote_name_via_shell(&shell, Path::new(REPO))
        .await
        .expect("missing upstream is Ok(None)");

    // Then
    assert_eq!(detected, None);
}

#[tokio::test]
async fn propagates_transport_error_when_user_shell_is_unreachable_during_remote_detection() {
    // Given — an unreachable supervisor shell
    let shell = InMemoryShell::new("alice");
    shell.is_unreachable("supervisor socket missing");

    // When
    let err = detect_default_remote_name_via_shell(&shell, Path::new(REPO))
        .await
        .expect_err("unreachable shell must fail instead of returning Ok(None)");

    // Then
    assert!(
        err.contains("supervisor socket missing"),
        "expected transport failure reason, got: {err}"
    );
}

#[tokio::test]
async fn lists_recent_remote_branches_filtered_and_deduplicated_through_the_users_shell() {
    // Given — remote branches across two remotes, with HEAD, duplicates, and an unsafe ref
    let shell = InMemoryShell::new("alice");
    shell.answers(
        format!("git -C '{REPO}' branch -r --sort=-committerdate --format='%(refname:short)'"),
        ExecOutput::succeeded(
            "upstream/HEAD\n\
             upstream/feature/one\n\
             origin/feature/other-remote\n\
             upstream/feature/one\n\
             upstream/master\n\
             upstream/feature/two\n",
        ),
    );

    // When — listing up to 2 branches under `upstream`
    let branches = list_recent_remote_branches_via_shell(&shell, Path::new(REPO), "upstream", 2)
        .await
        .expect("branch listing succeeds");

    // Then — HEAD, other remotes, and duplicates are excluded and limit is honored
    assert_eq!(
        branches,
        vec![
            "upstream/feature/one".to_string(),
            "upstream/master".to_string(),
        ]
    );
}

#[tokio::test]
async fn fails_listing_remote_branches_when_git_exits_nonzero_in_users_shell() {
    // Given — git fails inside the user shell
    let shell = InMemoryShell::new("alice");
    shell.answers(
        format!("git -C '{REPO}' branch -r --sort=-committerdate --format='%(refname:short)'"),
        ExecOutput::exited(128, "fatal: not a git repository"),
    );

    // When
    let err = list_recent_remote_branches_via_shell(&shell, Path::new(REPO), "origin", 50)
        .await
        .expect_err("git failure must return Err");

    // Then
    assert!(
        err.contains("not a git repository"),
        "expected git stderr in error, got: {err}"
    );
}

#[tokio::test]
async fn canonicalizes_a_directory_through_the_users_shell() {
    // Given — a symlinked directory resolved inside the user's shell
    let shell = InMemoryShell::new("alice");
    shell.answers(
        "cd '/home/alice/link-to-app' && pwd -P",
        ExecOutput::succeeded("/mnt/data/alice/app\n"),
    );

    // When
    let canonical = canonicalize_dir_via_shell(&shell, Path::new("/home/alice/link-to-app"))
        .await
        .expect("canonicalization succeeds");

    // Then
    assert_eq!(canonical, PathBuf::from("/mnt/data/alice/app"));
}
