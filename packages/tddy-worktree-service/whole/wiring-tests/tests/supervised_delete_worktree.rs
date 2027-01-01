//! Acceptance tests for supervised session deletion and cancelled-start worktree cleanup
//! (`delete_session_directory_via_shell`): verifies worktree git/rm runs through the session
//! user's `RemoteShell` (`OsUserShell`), while the daemon removes its own session directory.

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use pretty_assertions::assert_eq;
use tddy_core::session_lifecycle::unified_session_dir_path;
use tddy_core::{write_changeset_on, write_session_metadata_on, Changeset, SessionMetadata};
use tddy_projects::project_storage::{self, ProjectData};
use tddy_remote_shell_testing::{ExecOutput, InMemoryShell};
use tddy_session_activity::session_records::HostSessionRecords;
use tddy_session_split::as_user_session_deletion::delete_session_directory_via_shell;
use tddy_worktree_service::host_worktrees::GitHostWorktrees;

/// The records of a host with the shipped coding agents, over the real disk.
fn the_session_records() -> HostSessionRecords {
    HostSessionRecords::new(
        tddy_fs_testing::disk_fs(),
        Some(Arc::new(
            tddy_coding_agent_specs::CodingAgentRegistry::builtin()
                .expect("the built-in coding agents load"),
        )),
    )
}

fn write_project_and_session(
    sessions_base: &Path,
    projects_dir: &Path,
    session_id: &str,
    main_repo_path: &str,
    worktree_path: &str,
    changeset_worktree: Option<&str>,
) {
    let project = ProjectData {
        project_id: "proj-1".to_string(),
        name: "demo".to_string(),
        git_url: "https://example.invalid/demo.git".to_string(),
        main_repo_path: main_repo_path.to_string(),
        main_branch_ref: None,
        remote_name: None,
        host_repo_paths: std::collections::HashMap::new(),
        accounts: Vec::new(),
        local_gh: false,
        home_session_id: None,
        orchestrator_defaults: None,
        lifecycle: project_storage::ProjectLifecycle::default(),
    };
    project_storage::write_projects_on(&tddy_fs_testing::DiskFs, projects_dir, &[project])
        .expect("write projects");

    let session_dir = unified_session_dir_path(sessions_base, session_id);
    std::fs::create_dir_all(&session_dir).expect("create session dir");
    write_session_metadata_on(
        &tddy_fs_testing::DiskFs,
        &session_dir,
        &SessionMetadata {
            owner_subject: None,
            display_name: None,
            effort: None,
            session_id: session_id.to_string(),
            project_id: "proj-1".to_string(),
            created_at: "2026-12-22T00:00:00Z".to_string(),
            updated_at: "2026-12-22T00:00:00Z".to_string(),
            status: "active".to_string(),
            repo_path: Some(worktree_path.to_string()),
            pid: None,
            tool: Some("claude".to_string()),
            livekit_room: None,
            pending_elicitation: false,
            previous_session_id: None,
            session_type: Some("claude-cli".to_string()),
            model: None,
            cursor_chat_id: None,
            harness_resume_token: None,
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
            orchestration_mark: None,
            agent_conversations: Vec::new(),
        },
    )
    .expect("write metadata");

    write_changeset_on(
        &tddy_fs_testing::DiskFs,
        &session_dir,
        &Changeset {
            worktree: changeset_worktree.map(str::to_string),
            ..Changeset::default()
        },
    )
    .expect("write changeset");
}

#[tokio::test]
async fn delete_session_directory_via_shell_removes_owned_worktree_via_shell_and_deletes_session_dir(
) {
    // Given a supervised session whose owned `.worktrees/<id>` checkout lives in the user's repo
    let temp = tempfile::tempdir().unwrap();
    let sessions_base = temp.path().join("sessions");
    let projects_dir = temp.path().join("projects");
    let repo = "/home/dev/repo";
    let worktree = "/home/dev/repo/.worktrees/claude-cli-sess-a3";
    write_project_and_session(
        &sessions_base,
        &projects_dir,
        "sess-a3",
        repo,
        worktree,
        Some(worktree),
    );

    let removed = Arc::new(AtomicBool::new(false));
    let seen = Arc::clone(&removed);
    let shell = InMemoryShell::new("os-user:dev");
    shell.answers_when(move |req| {
        if req.command.contains("worktree remove --force") {
            seen.store(true, Ordering::SeqCst);
        }
        let body = if !req.command.contains("echo present") {
            ""
        } else if seen.load(Ordering::SeqCst) {
            "absent\n"
        } else {
            "present\n"
        };
        Some(ExecOutput::succeeded(body.as_bytes().to_vec()))
    });

    // When the session is deleted through the user's shell
    delete_session_directory_via_shell(
        &tddy_fs_testing::DiskFs,
        &shell,
        Some(&GitHostWorktrees),
        &sessions_base,
        "sess-a3",
        Some((
            &tddy_projects::project_storage::FileProjectStore::new(tddy_fs_testing::disk_fs()),
            &projects_dir,
        )),
        &the_session_records(),
    )
    .await
    .expect("supervised delete must succeed");

    // Then the daemon session dir is gone and git worktree remove ran through the shell
    assert!(
        !unified_session_dir_path(&sessions_base, "sess-a3").exists(),
        "daemon session directory must be removed"
    );
    let commands = shell.commands_run().join("\n");
    assert!(
        commands.contains(&format!("git -C '{repo}' worktree remove '{worktree}'")),
        "worktree removal must run through the user shell:\n{commands}"
    );
}

#[tokio::test]
async fn delete_session_directory_via_shell_leaves_non_owned_checkout_untouched() {
    // Given a session started against a client-supplied checkout (changeset records no worktree)
    let temp = tempfile::tempdir().unwrap();
    let sessions_base = temp.path().join("sessions");
    let projects_dir = temp.path().join("projects");
    let repo = "/home/dev/repo";
    let worktree = "/home/dev/repo/.worktrees/other-session";
    write_project_and_session(
        &sessions_base,
        &projects_dir,
        "sess-client",
        repo,
        worktree,
        None,
    );

    let shell = InMemoryShell::new("os-user:dev");

    // When the session is deleted through the user's shell
    delete_session_directory_via_shell(
        &tddy_fs_testing::DiskFs,
        &shell,
        Some(&GitHostWorktrees),
        &sessions_base,
        "sess-client",
        Some((
            &tddy_projects::project_storage::FileProjectStore::new(tddy_fs_testing::disk_fs()),
            &projects_dir,
        )),
        &the_session_records(),
    )
    .await
    .expect("delete must succeed");

    // Then the session directory is removed and NO shell commands touch the external checkout
    assert!(!unified_session_dir_path(&sessions_base, "sess-client").exists());
    assert_eq!(shell.commands_run(), Vec::<String>::new());
}

#[tokio::test]
async fn delete_session_directory_via_shell_prunes_registration_when_checkout_lived_inside_session_dir(
) {
    // Given a session whose worktree lived inside the daemon session directory
    let temp = tempfile::tempdir().unwrap();
    let sessions_base = temp.path().join("sessions");
    let projects_dir = temp.path().join("projects");
    let repo = "/home/dev/repo";
    let session_dir = unified_session_dir_path(&sessions_base, "sess-inside");
    let worktree = session_dir.join("worktree");
    let worktree_str = worktree.to_string_lossy().into_owned();
    write_project_and_session(
        &sessions_base,
        &projects_dir,
        "sess-inside",
        repo,
        &worktree_str,
        Some(&worktree_str),
    );

    let shell = InMemoryShell::new("os-user:dev");
    shell.answers_when(|_| Some(ExecOutput::succeeded(Vec::new())));

    // When the session is deleted through the user's shell
    delete_session_directory_via_shell(
        &tddy_fs_testing::DiskFs,
        &shell,
        Some(&GitHostWorktrees),
        &sessions_base,
        "sess-inside",
        Some((
            &tddy_projects::project_storage::FileProjectStore::new(tddy_fs_testing::disk_fs()),
            &projects_dir,
        )),
        &the_session_records(),
    )
    .await
    .expect("delete must succeed");

    // Then the session dir is gone and `git worktree prune` ran through the user shell
    assert!(!session_dir.exists());
    let commands = shell.commands_run().join("\n");
    assert!(
        commands.contains(&format!("git -C '{repo}' worktree prune")),
        "git worktree prune must run through the user shell:\n{commands}"
    );
}
