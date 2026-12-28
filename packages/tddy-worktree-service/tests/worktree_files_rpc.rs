//! ConnectionService worktree Code-pane RPCs (`ListWorktreeDirectory`, `ReadWorktreeFile`).
//!
//! These assert per-directory listing rooted at a session's git worktree (`.gitignore`-aware,
//! `.git`-excluded), size-capped UTF-8 reads, worktree-list validation, and traversal/auth
//! rejection. Handlers are not implemented yet.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use tddy_daemon_kernel::config::DaemonConfig;
use tddy_daemon_kernel::user_paths::projects_path_for_user;
use tddy_rpc::{Code, Request};
use tddy_service::proto::worktree::*;
use tddy_worktree_service::project_storage::{self, ProjectData};
use tddy_worktree_service::test_util::TEST_TOKEN;
use tddy_worktree_service::WorktreeServiceImpl;

type UserResolver = Arc<dyn Fn(&str) -> Option<String> + Send + Sync>;

const MAIN_RS: &str = "fn main() { println!(\"worktree-code-pane\"); }\n";

fn test_config_for_os_user(os_user: &str) -> DaemonConfig {
    let yaml = r#"
"#;
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.yaml");
    std::fs::write(&path, yaml).unwrap();
    std::fs::write(
        std::path::Path::new(&(path))
            .parent()
            .expect("a config directory")
            .join("users.yaml"),
        format!("- github_user: \"testuser\"\n  os_user: \"{os_user}\"\n"),
    )
    .unwrap();
    DaemonConfig::load_on(&tddy_fs_testing::DiskFs, &path).unwrap()
}

fn test_service(sessions_base: PathBuf, os_user: &str) -> WorktreeServiceImpl {
    let config = test_config_for_os_user(os_user);
    let tddy_data_dir = sessions_base.clone();
    let user_resolver: UserResolver = Arc::new(|token| {
        if token == TEST_TOKEN {
            Some("testuser".to_string())
        } else {
            None
        }
    });
    WorktreeServiceImpl::new(
        tddy_workspace_bins::git_stub::git_program(),
        config,
        tddy_data_dir,
        user_resolver,
        tddy_fs_testing::disk_fs(),
    )
}

fn require_git() {
    let ok = tddy_workspace_bins::git_stub::command()
        .arg("--version")
        .status()
        .map(|s| s.success())
        .unwrap_or(false);
    assert!(ok, "git must be available for worktree Code-pane RPC tests");
}

fn run_git(cwd: &Path, args: &[&str]) {
    let st = tddy_workspace_bins::git_stub::command()
        .current_dir(cwd)
        .args(args)
        .status()
        .unwrap_or_else(|e| panic!("git {args:?} in {cwd:?}: {e}"));
    assert!(st.success(), "git {args:?} failed in {cwd:?}");
}

/// A registered project whose main repo has a secondary worktree (`wt-feature`) populated with
/// `README.md` (tracked), `src/main.rs` (untracked), and an ignored `secret.txt`
/// (via the worktree's `info/exclude`, so no tracked `.gitignore` is added).
struct Fixture {
    service: WorktreeServiceImpl,
    project_id: String,
    worktree_path: String,
    /// The project's `main_repo_path` — the **primary** worktree, which the host-document picker
    /// browses to offer project-repo files.
    main_repo_path: String,
    _data_dir: tempfile::TempDir,
    _tmp: tempfile::TempDir,
}

fn a_project_with_worktree(os_user: &str) -> Fixture {
    let data_dir = tempfile::tempdir().unwrap();
    let service = test_service(
        tddy_fs_testing::disk_fs(),
        data_dir.path().to_path_buf(),
        os_user,
    );
    let projects_dir =
        projects_path_for_user(os_user, Some(data_dir.path())).expect("projects dir");

    let tmp = tempfile::tempdir().unwrap();
    let repo = tmp.path().join("main");
    std::fs::create_dir_all(&repo).unwrap();
    run_git(&repo, &["init", "-q"]);
    run_git(&repo, &["config", "user.email", "t@e.st"]);
    run_git(&repo, &["config", "user.name", "t"]);
    std::fs::write(repo.join("README.md"), "# Hello Worktree\n\n- alpha\n").unwrap();
    run_git(&repo, &["add", "README.md"]);
    run_git(&repo, &["commit", "-q", "-m", "init"]);

    let wt = tmp.path().join("wt-feature");
    run_git(
        &repo,
        &[
            "worktree",
            "add",
            "-q",
            wt.to_str().unwrap(),
            "-b",
            "feature-x",
        ],
    );

    // Ignore `secret.txt` via this worktree's private excludes (a linked worktree's `.git` is a
    // file, so its excludes live under the main repo's `.git/worktrees/<name>/info/`).
    let wt_info = repo.join(".git/worktrees/wt-feature/info");
    std::fs::create_dir_all(&wt_info).unwrap();
    std::fs::write(wt_info.join("exclude"), "secret.txt\n").unwrap();

    std::fs::create_dir_all(wt.join("src")).unwrap();
    std::fs::write(wt.join("src/main.rs"), MAIN_RS).unwrap();
    std::fs::write(wt.join("secret.txt"), "SECRET=must-not-appear\n").unwrap();

    let main_repo_path = repo.canonicalize().unwrap();
    let project_id = uuid::Uuid::new_v4().to_string();
    project_storage::add_project_on(
        &tddy_fs_testing::DiskFs,
        &projects_dir,
        ProjectData {
            project_id: project_id.clone(),
            name: "code-pane-rpc-test".to_string(),
            git_url: "https://example.com/r.git".to_string(),
            main_repo_path: main_repo_path.display().to_string(),
            main_branch_ref: None,
            remote_name: None,
            host_repo_paths: std::collections::HashMap::new(),
            accounts: Vec::new(),
            local_gh: false,
            home_session_id: None,
            orchestrator_defaults: None,
            lifecycle: Default::default(),
        },
    )
    .unwrap();

    Fixture {
        service,
        project_id,
        worktree_path: wt.canonicalize().unwrap().display().to_string(),
        main_repo_path: main_repo_path.display().to_string(),
        _data_dir: data_dir,
        _tmp: tmp,
    }
}

/// The host-document picker offers project-repo files by listing the project's **primary** worktree
/// rather than through a dedicated RPC. `worktree_path_is_listed` matches any row of
/// `git worktree list`, and the primary is the first row — but nothing exercised that until now, and
/// the whole `PROJECT_REPO` picker scope rests on it. If this ever stops holding, the picker needs a
/// `ListProjectRepoDirectory` RPC instead of a different `worktree_path`.
#[tokio::test]
async fn list_worktree_directory_lists_the_projects_primary_worktree() {
    // Given — a registered project whose main repo holds a tracked README
    require_git();
    let os_user = std::env::var("USER").expect("USER must be set");
    let fixture = a_project_with_worktree(&os_user);

    // When — the primary worktree is listed by its `main_repo_path`
    let entries = fixture
        .service
        .list_worktree_directory(Request::direct(ListWorktreeDirectoryRequest {
            session_token: TEST_TOKEN.to_string(),
            project_id: fixture.project_id.clone(),
            worktree_path: fixture.main_repo_path.clone(),
            rel_path: String::new(),
        }))
        .await
        .expect("the primary worktree must be listable")
        .into_inner()
        .entries;

    // Then — the repo's checked-in file is offered, with its real size
    let names: Vec<&str> = entries.iter().map(|e| e.name.as_str()).collect();
    assert_eq!(names, vec!["README.md"]);
    assert_eq!(
        entries[0].size_bytes,
        "# Hello Worktree\n\n- alpha\n".len() as u64
    );
    assert!(!entries[0].is_dir);
}

/// Acceptance: an invalid session token is rejected before any filesystem access.
#[tokio::test]
async fn list_worktree_directory_rejects_invalid_session() {
    // Given
    let os_user = std::env::var("USER").expect("USER must be set");
    let service = test_service(
        tddy_fs_testing::disk_fs(),
        tempfile::tempdir().unwrap().path().to_path_buf(),
        &os_user,
    );

    // When
    let err = service
        .list_worktree_directory(Request::direct(ListWorktreeDirectoryRequest {
            session_token: "bad".to_string(),
            project_id: "p1".to_string(),
            worktree_path: "/tmp".to_string(),
            rel_path: "".to_string(),
        }))
        .await
        .unwrap_err();

    // Then
    assert_eq!(err.code, Code::Unauthenticated);
}

/// Acceptance: an unknown `project_id` yields NOT_FOUND.
#[tokio::test]
async fn list_worktree_directory_unknown_project_not_found() {
    // Given
    let os_user = std::env::var("USER").expect("USER must be set");
    projects_path_for_user(&os_user, None).expect("projects path for current user");
    let service = test_service(
        tddy_fs_testing::disk_fs(),
        tempfile::tempdir().unwrap().path().to_path_buf(),
        &os_user,
    );

    // When
    let err = service
        .list_worktree_directory(Request::direct(ListWorktreeDirectoryRequest {
            session_token: TEST_TOKEN.to_string(),
            project_id: "00000000-0000-0000-0000-000000000099".to_string(),
            worktree_path: "/tmp".to_string(),
            rel_path: "".to_string(),
        }))
        .await
        .unwrap_err();

    // Then
    assert_eq!(err.code, Code::NotFound);
}

/// Acceptance: a `worktree_path` that is not in the project's `git worktree list` is rejected.
#[tokio::test]
async fn list_worktree_directory_rejects_worktree_not_in_git_list() {
    // Given — a real registered project, but a bogus worktree path.
    require_git();
    let os_user = std::env::var("USER").expect("USER must be set");
    let fixture = a_project_with_worktree(&os_user);

    // When
    let err = fixture
        .service
        .list_worktree_directory(Request::direct(ListWorktreeDirectoryRequest {
            session_token: TEST_TOKEN.to_string(),
            project_id: fixture.project_id.clone(),
            worktree_path: "/tmp/not-a-worktree".to_string(),
            rel_path: "".to_string(),
        }))
        .await
        .unwrap_err();

    // Then — a client/security error, never a successful listing outside the git worktree list.
    assert_ne!(err.code, Code::Ok);
    assert!(
        matches!(
            err.code,
            Code::InvalidArgument
                | Code::PermissionDenied
                | Code::FailedPrecondition
                | Code::NotFound
        ),
        "unlisted worktree path must be rejected, got {:?}",
        err.code
    );
}

/// Acceptance: listing the worktree root returns its files and directories, excluding `.git` and
/// ignored paths.
#[tokio::test]
async fn list_worktree_directory_returns_root_entries_excluding_ignored() {
    // Given
    require_git();
    let os_user = std::env::var("USER").expect("USER must be set");
    let fixture = a_project_with_worktree(&os_user);

    // When
    let entries = fixture
        .service
        .list_worktree_directory(Request::direct(ListWorktreeDirectoryRequest {
            session_token: TEST_TOKEN.to_string(),
            project_id: fixture.project_id.clone(),
            worktree_path: fixture.worktree_path.clone(),
            rel_path: "".to_string(),
        }))
        .await
        .expect("ListWorktreeDirectory should succeed for a listed worktree")
        .into_inner()
        .entries;

    // Then — git metadata / dotfile visibility can vary, so assert on the entries that matter:
    // the source dir and README.md are present; `.git` and the ignored `secret.txt` are not.
    let names: Vec<String> = entries.iter().map(|e| e.name.clone()).collect();
    assert!(names.contains(&"src".to_string()), "got {names:?}");
    assert!(names.contains(&"README.md".to_string()), "got {names:?}");
    assert!(!names.contains(&".git".to_string()), "got {names:?}");
    assert!(!names.contains(&"secret.txt".to_string()), "got {names:?}");
    let src = entries.iter().find(|e| e.name == "src").unwrap();
    assert!(src.is_dir, "src must be reported as a directory");
}

/// Acceptance: a listed file carries its on-disk size, so a host-document picker can refuse an
/// oversized document against `max_attachment_bytes` before ever requesting it.
#[tokio::test]
async fn list_worktree_directory_reports_a_files_size_in_bytes() {
    // Given — a worktree file of a known byte length
    require_git();
    let os_user = std::env::var("USER").expect("USER must be set");
    let fixture = a_project_with_worktree(&os_user);
    let notes = "the picker weighs this exact document against the host's cap\n";
    std::fs::write(Path::new(&fixture.worktree_path).join("notes.md"), notes).unwrap();

    // When
    let entries = fixture
        .service
        .list_worktree_directory(Request::direct(ListWorktreeDirectoryRequest {
            session_token: TEST_TOKEN.to_string(),
            project_id: fixture.project_id.clone(),
            worktree_path: fixture.worktree_path.clone(),
            rel_path: "".to_string(),
        }))
        .await
        .expect("ListWorktreeDirectory should succeed for a listed worktree")
        .into_inner()
        .entries;

    // Then — the row reports the file's real byte count, not a placeholder 0
    assert_eq!(
        entries
            .iter()
            .find(|e| e.name == "notes.md")
            .map(|e| e.size_bytes),
        Some(notes.len() as u64),
        "notes.md must be listed with its on-disk size, got {:?}",
        entries
            .iter()
            .map(|e| (e.name.clone(), e.size_bytes))
            .collect::<Vec<_>>()
    );
}

/// Acceptance: reading a file under the worktree returns its exact UTF-8 contents.
#[tokio::test]
async fn read_worktree_file_returns_utf8_content() {
    // Given
    require_git();
    let os_user = std::env::var("USER").expect("USER must be set");
    let fixture = a_project_with_worktree(&os_user);

    // When
    let resp = fixture
        .service
        .read_worktree_file(Request::direct(ReadWorktreeFileRequest {
            session_token: TEST_TOKEN.to_string(),
            project_id: fixture.project_id.clone(),
            worktree_path: fixture.worktree_path.clone(),
            rel_path: "src/main.rs".to_string(),
        }))
        .await
        .expect("ReadWorktreeFile should succeed for a file under the worktree")
        .into_inner();

    // Then
    assert_eq!(resp.content_utf8, MAIN_RS);
    assert!(!resp.truncated);
    assert_eq!(resp.byte_size, MAIN_RS.len() as u64);
}

/// Acceptance: a traversal `rel_path` never reads outside the worktree root.
#[tokio::test]
async fn read_worktree_file_rejects_traversal() {
    // Given
    require_git();
    let os_user = std::env::var("USER").expect("USER must be set");
    let fixture = a_project_with_worktree(&os_user);

    // When / Then
    for malicious in ["../../etc/passwd", "..\\secret.txt", "src/../../secret.txt"] {
        let err = fixture
            .service
            .read_worktree_file(Request::direct(ReadWorktreeFileRequest {
                session_token: TEST_TOKEN.to_string(),
                project_id: fixture.project_id.clone(),
                worktree_path: fixture.worktree_path.clone(),
                rel_path: malicious.to_string(),
            }))
            .await
            .unwrap_err();
        assert!(
            matches!(
                err.code,
                Code::InvalidArgument | Code::PermissionDenied | Code::FailedPrecondition
            ),
            "malicious rel_path {malicious:?} must be rejected, got {:?}",
            err.code
        );
    }
}
