//! The `SESSION_WORKTREE` host-document gate over the real git listing: the reads are
//! `tddy-worktree-service`'s, which a deep module's own tests may not depend on.

#![cfg(unix)]

mod no_projects;

use std::path::Path;

use tddy_changeset_api::api::session_lifecycle::unified_session_dir_path;
use tddy_changeset_api::api::session_metadata::SessionMetadata;
use tddy_rpc::Code;
use tddy_service_interface::proto::types::HostDocumentScope;
use tddy_session_files::host_documents::{read_host_document_bytes_on, HostDocumentRoots};

const SESSION_ID: &str = "aaaaaaaa-aaaa-7aaa-8aaa-aaaaaaaaaaaa";
const PROJECT_ID: &str = "host-doc-proj";

fn caller() -> String {
    std::env::var("USER").expect("USER")
}

/// None of these scopes resolve against the staging base; naming a path that exists nowhere
/// keeps that explicit (and fails loudly if one of them ever starts reaching for it).
fn unused_staging_base() -> &'static Path {
    Path::new("/nonexistent-staging-base")
}

/// A data root + the owning session's directory.
fn a_session() -> (tempfile::TempDir, std::path::PathBuf) {
    let data = tempfile::tempdir().unwrap();
    let session_dir = unified_session_dir_path(data.path(), SESSION_ID);
    std::fs::create_dir_all(&session_dir).unwrap();
    (data, session_dir)
}

fn write_session_metadata(session_dir: &std::path::Path, repo_path: Option<&str>) {
    let meta = SessionMetadata {
        owner_subject: None,
        display_name: None,
        effort: None,
        session_id: SESSION_ID.to_string(),
        project_id: PROJECT_ID.to_string(),
        created_at: "2026-01-01T00:00:00Z".to_string(),
        updated_at: "2026-01-01T00:00:00Z".to_string(),
        status: "running".to_string(),
        repo_path: repo_path.map(str::to_string),
        pid: None,
        tool: None,
        livekit_room: None,
        pending_elicitation: false,
        previous_session_id: None,
        session_type: None,
        model: None,
        activity_status: None,
        hook_token: None,
        sandbox: None,
        agent: None,
        recipe: None,
        agents: Vec::new(),
        agents_rev: 0,
        legacy_specialized_agents: Vec::new(),
        codebase_daemon_instance_id: None,
        codebase_session_id: None,
        agent_daemon_instance_id: None,
        agent_session_id: None,
        ssh_config_host: None,
        target: None,
        managed_codebase: false,
        session_role: None,
        tmux_session: None,
        cursor_chat_id: None,
        harness_resume_token: None,
        orchestration_mark: None,
        agent_conversations: Vec::new(),
    };
    tddy_changeset_api::api::session_metadata::write_session_metadata_on(
        &tddy_fs_testing::DiskFs,
        session_dir,
        &meta,
    )
    .unwrap();
}

/// AC(hd-8) — a SESSION_WORKTREE path not surfaced by the git listing is refused.
#[test]
fn read_host_document_refuses_a_worktree_relative_path_not_surfaced_by_the_listing() {
    // Given — a git repo with a tracked file and a gitignored file
    let repo = tempfile::tempdir().unwrap();
    let run = |args: &[&str]| {
        tddy_workspace_bins::git_stub::git_program()
            .command()
            .args(args)
            .current_dir(repo.path())
            .env("GIT_AUTHOR_NAME", "T")
            .env("GIT_AUTHOR_EMAIL", "t@t.com")
            .env("GIT_COMMITTER_NAME", "T")
            .env("GIT_COMMITTER_EMAIL", "t@t.com")
            .status()
            .expect("git");
    };
    run(&["init", "-q"]);
    run(&["config", "user.email", "t@t.com"]);
    run(&["config", "user.name", "T"]);
    std::fs::write(repo.path().join("listed.txt"), b"ok").unwrap();
    std::fs::write(repo.path().join(".gitignore"), "secret.txt\n").unwrap();
    std::fs::write(repo.path().join("secret.txt"), b"hidden").unwrap();
    run(&["add", "listed.txt", ".gitignore"]);
    run(&["commit", "-q", "-m", "init"]);

    // ... and a session whose repo_path is that worktree
    let (data, session_dir) = a_session();
    write_session_metadata(&session_dir, Some(repo.path().to_str().unwrap()));

    // When / Then — the gitignored file is not surfaced by the listing, so it is refused
    let err = read_host_document_bytes_on(
        &tddy_workspace_bins::git_stub::git_program(),
        &tddy_fs_testing::DiskFs,
        HostDocumentRoots {
            os_user: &caller(),
            tddy_data_dir: data.path(),
            staging_base_dir: unused_staging_base(),
            projects: &no_projects::NoProjects,
            worktree_files: Some(&tddy_worktree_service::host_worktrees::GitHostWorktrees),
        },
        HostDocumentScope::SessionWorktree,
        SESSION_ID,
        "",
        "secret.txt",
    )
    .unwrap_err();
    assert_eq!(err.code, Code::PermissionDenied);
}
