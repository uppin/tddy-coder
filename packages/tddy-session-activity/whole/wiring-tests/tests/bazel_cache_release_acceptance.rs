//! A deleted session whose worktree git cannot remove loses the directory itself, and the worktree's
//! Bazel output base with it.
//!
//! One test: it points the process's `HOME` at a temporary home, which no other test may see.

use pretty_assertions::assert_eq;
use tddy_changeset_api::api::changeset::Changeset;
use tddy_changeset_api::api::session_lifecycle::unified_session_dir_path;
use tddy_changeset_api::api::session_metadata::{
    write_session_metadata_on, InitialToolSessionMetadataOpts, SessionMetadata,
};
use tddy_changeset_api::api::store::write_changeset_on;

const SESSION: &str = "session-1";

#[test]
fn deleting_a_session_deletes_the_bazel_output_base_of_a_worktree_no_repository_knows() {
    // Given a session with a worktree of its own, whose project is not registered here
    let host = tempfile::tempdir().expect("a temporary host");
    let root = host.path().canonicalize().expect("the host's directory");
    let worktree = root.join("repo/.worktrees/session-1");
    std::fs::create_dir_all(&worktree).expect("the worktree");
    let sessions_base = root.join("tddy");
    let session_dir = unified_session_dir_path(&sessions_base, SESSION);
    std::fs::create_dir_all(&session_dir).expect("the session directory");
    let worktree_name = worktree.to_str().unwrap().to_string();
    let metadata = SessionMetadata::initial_tool(
        SESSION.to_string(),
        InitialToolSessionMetadataOpts {
            project_id: "proj-1".to_string(),
            session_type: Some("workspace".to_string()),
            repo_path: Some(worktree_name.clone()),
            ..InitialToolSessionMetadataOpts::default()
        },
    );
    write_session_metadata_on(&tddy_fs_testing::DiskFs, &session_dir, &metadata)
        .expect("the session's metadata");
    write_changeset_on(
        &tddy_fs_testing::DiskFs,
        &session_dir,
        &Changeset {
            worktree: Some(worktree_name.clone()),
            ..Changeset::default()
        },
    )
    .expect("the session's changeset");

    // And Bazel's output base for that worktree
    let home = root.join("home");
    std::env::set_var("HOME", &home);
    std::env::remove_var("XDG_CACHE_HOME");
    let caches = if cfg!(target_os = "macos") {
        "Library/Caches/bazel"
    } else {
        ".cache/bazel"
    };
    let output_base = home.join(caches).join("_bazel_dev/0123");
    std::fs::create_dir_all(&output_base).expect("the output base");
    std::fs::write(output_base.join("DO_NOT_BUILD_HERE"), &worktree_name).expect("its marker");

    // When
    tddy_session_activity::session_deletion::delete_session_directory_on(
        &tddy_workspace_bins::git_stub::git_program(),
        &tddy_fs_testing::DiskFs,
        &sessions_base,
        SESSION,
        None,
        None,
        Some(&tddy_worktree_service::host_worktrees::GitHostWorktrees),
    )
    .expect("the session is deleted");

    // Then
    assert_eq!((worktree.exists(), output_base.exists()), (false, false));
}
