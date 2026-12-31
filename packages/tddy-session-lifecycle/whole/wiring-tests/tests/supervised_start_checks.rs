//! Start-time chain-base and primary-checkout reuse checks routed through the session user's
//! `RemoteShell` (`OsUserShell` on supervised hosts), never touching the user's repository in-process.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use pretty_assertions::assert_eq;
use tddy_agent_launch::supervised_start_checks::{
    primary_checkout_holder_via_shell, resolve_chain_base_ref_via_shell,
    the_primary_checkout_via_shell, UserShell,
};
use tddy_core::session_lifecycle::unified_session_dir_path;
use tddy_core::{write_changeset_on, Changeset};
use tddy_daemon_kernel::live_sessions::LiveSessions;
use tddy_projects::project_storage::{write_projects_on, ProjectData};
use tddy_remote_shell_testing::{ExecOutput, InMemoryShell};
use tddy_worktree_service_rules::primary_checkout_claim::{SessionClaim, SessionListing};

const USER_REPO: &str = "/nonexistent-on-host/home/alice/repos/app";
const PARENT_ID: &str = "01a29f00-0000-7000-8000-000000000010";
const PROJECT_ID: &str = "proj-supervised-start";

/// The user's shell double, with the real git commands of `tddy-git` run through it.
fn user_of(shell: &InMemoryShell) -> UserShell<'_> {
    UserShell {
        git: &tddy_git::GitCli,
        shell,
    }
}

struct StaticListing(Vec<SessionClaim>);

impl SessionListing for StaticListing {
    fn sessions(&self) -> anyhow::Result<Vec<SessionClaim>> {
        Ok(self.0.clone())
    }
}

fn project_at(path: &str) -> ProjectData {
    ProjectData {
        project_id: PROJECT_ID.to_string(),
        name: "app".to_string(),
        git_url: String::new(),
        main_repo_path: path.to_string(),
        main_branch_ref: None,
        remote_name: None,
        host_repo_paths: HashMap::new(),
        accounts: Vec::new(),
        local_gh: false,
        home_session_id: None,
        orchestrator_defaults: None,
        lifecycle: Default::default(),
    }
}

#[tokio::test]
async fn resolves_code_session_parent_chain_base_using_remote_and_canonical_paths_from_users_shell()
{
    // Given — a parent session whose repo path does not exist on the daemon host (e.g. 0700 home)
    let sessions = tempfile::tempdir().expect("sessions tempdir");
    let parent_dir = unified_session_dir_path(sessions.path(), PARENT_ID);
    std::fs::create_dir_all(&parent_dir).expect("create parent dir");
    let cs = Changeset {
        branch: Some("feature/parent".to_string()),
        repo_path: Some("/nonexistent-on-host/home/alice/link/app".to_string()),
        ..Changeset::default()
    };
    write_changeset_on(&tddy_fs_testing::DiskFs, &parent_dir, &cs).expect("write parent changeset");

    let shell = InMemoryShell::new("alice");
    shell.answers(
        format!("git -C '{USER_REPO}' rev-parse --abbrev-ref '@{{upstream}}'"),
        ExecOutput::succeeded("upstream/master\n"),
    );
    shell.answers(
        "cd '/nonexistent-on-host/home/alice/link/app' && pwd -P",
        ExecOutput::succeeded(format!("{USER_REPO}\n")),
    );
    shell.answers(
        format!("cd '{USER_REPO}' && pwd -P"),
        ExecOutput::succeeded(format!("{USER_REPO}\n")),
    );

    // When
    let resolved = resolve_chain_base_ref_via_shell(
        &tddy_fs_testing::disk_fs(),
        user_of(&shell),
        sessions.path(),
        Some(PARENT_ID),
        Path::new(USER_REPO),
        "",
        "feature/child",
    )
    .await
    .expect("chain base resolves via user shell");

    // Then
    assert_eq!(resolved.as_deref(), Some("upstream/feature/parent"));
}

#[tokio::test]
async fn rejects_code_session_parent_chain_base_when_canonical_repos_differ_via_users_shell() {
    // Given — a parent session pointing to a different canonical repo in the user's shell
    let sessions = tempfile::tempdir().expect("sessions tempdir");
    let parent_dir = unified_session_dir_path(sessions.path(), PARENT_ID);
    std::fs::create_dir_all(&parent_dir).expect("create parent dir");
    let cs = Changeset {
        branch: Some("feature/parent".to_string()),
        repo_path: Some("/nonexistent-on-host/home/alice/repos/other".to_string()),
        ..Changeset::default()
    };
    write_changeset_on(&tddy_fs_testing::DiskFs, &parent_dir, &cs).expect("write parent changeset");

    let shell = InMemoryShell::new("alice");
    shell.answers(
        format!("git -C '{USER_REPO}' rev-parse --abbrev-ref '@{{upstream}}'"),
        ExecOutput::succeeded("origin/master\n"),
    );
    shell.answers(
        "cd '/nonexistent-on-host/home/alice/repos/other' && pwd -P",
        ExecOutput::succeeded("/nonexistent-on-host/home/alice/repos/other\n"),
    );
    shell.answers(
        format!("cd '{USER_REPO}' && pwd -P"),
        ExecOutput::succeeded(format!("{USER_REPO}\n")),
    );

    // When
    let err = resolve_chain_base_ref_via_shell(
        &tddy_fs_testing::disk_fs(),
        user_of(&shell),
        sessions.path(),
        Some(PARENT_ID),
        Path::new(USER_REPO),
        "",
        "feature/child",
    )
    .await
    .expect_err("different repositories must be refused");

    // Then
    assert!(
        err.contains("does not match"),
        "expected repo mismatch error, got: {err}"
    );
}

#[tokio::test]
async fn identifies_primary_checkout_reuse_and_live_holder_through_the_users_shell() {
    // Given — a project whose primary checkout has `master` checked out, and a live session in it
    let data_dir = tempfile::tempdir().expect("data dir");
    let projects_dir = data_dir.path().join("projects");
    write_projects_on(
        &tddy_fs_testing::DiskFs,
        &projects_dir,
        &[project_at(USER_REPO)],
    )
    .expect("write project");

    let shell = InMemoryShell::new("alice");
    shell.answers(format!("[ -d '{USER_REPO}' ]"), ExecOutput::succeeded(""));
    shell.answers(
        format!("git -C '{USER_REPO}' worktree list --porcelain"),
        ExecOutput::succeeded(format!(
            "worktree {USER_REPO}\nHEAD 1111111111111111111111111111111111111111\nbranch refs/heads/master\n"
        )),
    );
    shell.answers(
        format!("cd '{USER_REPO}' && pwd -P"),
        ExecOutput::succeeded(format!("{USER_REPO}\n")),
    );

    // When — checking a start that works on `origin/master`
    let held = the_primary_checkout_via_shell(
        &tddy_projects::project_storage::FileProjectStore::new(tddy_fs_testing::disk_fs()),
        user_of(&shell),
        data_dir.path(),
        "alice",
        "",
        "work_on_selected_branch",
        "origin/master",
        PROJECT_ID,
        true,
    )
    .await;

    // Then — primary checkout reuse is detected purely through the user shell
    assert_eq!(held, Some(PathBuf::from(USER_REPO)));

    let live = LiveSessions::of(["sess-holder"]);
    let listing = StaticListing(vec![SessionClaim {
        session_id: "sess-holder".to_string(),
        name: "holder".to_string(),
        repo_path: Some(PathBuf::from(USER_REPO)),
        is_workspace: false,
    }]);
    let holder = primary_checkout_holder_via_shell(
        user_of(&shell),
        &[project_at(USER_REPO)],
        &live,
        &listing,
        Path::new(USER_REPO),
    )
    .await;
    assert_eq!(
        holder.map(|h| h.session_id),
        Some("sess-holder".to_string())
    );
}

#[tokio::test]
async fn returns_none_when_selected_branch_worktree_is_a_linked_worktree_via_users_shell() {
    // Given — `feature/x` is checked out in a linked worktree, not the primary checkout
    let data_dir = tempfile::tempdir().expect("data dir");
    let projects_dir = data_dir.path().join("projects");
    write_projects_on(
        &tddy_fs_testing::DiskFs,
        &projects_dir,
        &[project_at(USER_REPO)],
    )
    .expect("write project");
    let linked = format!("{USER_REPO}/.worktrees/feat-x");

    let shell = InMemoryShell::new("alice");
    shell.answers(format!("[ -d '{USER_REPO}' ]"), ExecOutput::succeeded(""));
    shell.answers(
        format!("git -C '{USER_REPO}' worktree list --porcelain"),
        ExecOutput::succeeded(format!(
            "worktree {USER_REPO}\nHEAD 1111\nbranch refs/heads/master\n\n\
             worktree {linked}\nHEAD 2222\nbranch refs/heads/feature/x\n"
        )),
    );
    shell.answers(
        format!("cd '{USER_REPO}' && pwd -P"),
        ExecOutput::succeeded(format!("{USER_REPO}\n")),
    );
    shell.answers(
        format!("cd '{linked}' && pwd -P"),
        ExecOutput::succeeded(format!("{linked}\n")),
    );

    // When
    let held = the_primary_checkout_via_shell(
        &tddy_projects::project_storage::FileProjectStore::new(tddy_fs_testing::disk_fs()),
        user_of(&shell),
        data_dir.path(),
        "alice",
        "",
        "work_on_selected_branch",
        "origin/feature/x",
        PROJECT_ID,
        true,
    )
    .await;

    // Then — a linked worktree is not the primary checkout
    assert_eq!(held, None);
}
