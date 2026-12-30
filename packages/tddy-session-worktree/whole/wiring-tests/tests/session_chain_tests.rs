//! Session-chain resolution over real git and session trees: the suites that were
//! `session_chain.rs`'s in-crate tests, moved to the wiring tests when the crate took git
//! through the `GitPlumbing` port (they need the real `GitCli`, which the crate itself may
//! not name).

use std::fs;
use std::path::Path;
use tddy_changeset_api::api::changeset::{Changeset, ChangesetState};
use tddy_changeset_api::api::session_lifecycle::unified_session_dir_path;
use tddy_changeset_api::api::store::write_changeset_on;
use tddy_session_worktree::{
    integrate_chain_base_into_session_worktree_bootstrap,
    resolve_chain_integration_base_ref_from_parent_session_on, ChainParent,
};
use tddy_workflow::ids::WorkflowState;
use tddy_workspace_bins::git_stub::git_program;

fn tmp_sessions_parent_with_branch(
    label: &str,
    branch: Option<&str>,
) -> (std::path::PathBuf, String, std::path::PathBuf) {
    let base = std::env::temp_dir().join(format!(
        "tddy-session-chain-unit-{}-{}-{}",
        label.replace('/', "_"),
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0)
    ));
    let _ = fs::remove_dir_all(&base);
    let repo = base.join("repo");
    fs::create_dir_all(&repo).unwrap();
    let repo_canon = repo.canonicalize().unwrap();
    let parent_id = "018faaaa-bbbb-7ccc-ddee-00000000aa01";
    let sessions_home = base.join("sessions-home");
    let parent_dir = unified_session_dir_path(&sessions_home, parent_id);
    fs::create_dir_all(&parent_dir).unwrap();
    let mut cs = Changeset {
        name: Some("unit-parent".into()),
        repo_path: Some(repo_canon.to_string_lossy().into_owned()),
        state: ChangesetState {
            current: WorkflowState::new("Planned"),
            ..Changeset::default().state
        },
        ..Changeset::default()
    };
    if let Some(b) = branch {
        cs.branch_suggestion = Some(b.to_string());
    }
    write_changeset_on(&tddy_fs_testing::DiskFs, &parent_dir, &cs).unwrap();
    (sessions_home, parent_id.to_string(), repo_canon)
}

fn git(repo: &Path, args: &[&str]) {
    let o = tddy_workspace_bins::git_stub::command()
        .args(args)
        .current_dir(repo)
        .output()
        .unwrap();
    assert!(
        o.status.success(),
        "git {} failed: {}",
        args.join(" "),
        String::from_utf8_lossy(&o.stderr)
    );
}

fn init_repo_with_origin_feature_x(repo: &Path) {
    fs::create_dir_all(repo).unwrap();
    git(repo, &["init"]);
    git(repo, &["config", "user.email", "test@test.com"]);
    git(repo, &["config", "user.name", "Test"]);
    fs::write(repo.join("README"), "initial").unwrap();
    git(repo, &["add", "README"]);
    git(repo, &["commit", "-m", "initial"]);
    git(repo, &["branch", "-M", "master"]);
    git(repo, &["remote", "add", "origin", repo.to_str().unwrap()]);
    git(repo, &["push", "-u", "origin", "master"]);
    git(repo, &["checkout", "-b", "feature/x"]);
    fs::write(repo.join("feat"), "x").unwrap();
    git(repo, &["add", "feat"]);
    git(repo, &["commit", "-m", "feat"]);
    git(repo, &["push", "-u", "origin", "feature/x"]);
    git(repo, &["checkout", "master"]);
}

/// Granular RED: success path must return `Ok` once the PlanDirInvalid gate is removed.
#[test]
fn unit_resolve_chain_returns_ok_when_parent_has_branch_and_matching_repo() {
    // Given
    let (sessions_home, parent_id, repo) =
        tmp_sessions_parent_with_branch("ok", Some("feature/u1"));

    // When
    let got = resolve_chain_integration_base_ref_from_parent_session_on(
        &git_program(),
        &tddy_git::GitCli,
        &tddy_fs_testing::DiskFs,
        &sessions_home,
        &parent_id,
        &repo,
    );
    let _ = fs::remove_dir_all(sessions_home.parent().unwrap());

    // Then
    assert_eq!(
        got.expect("resolver must return Ok(origin/...) for valid parent branch + repo"),
        "origin/feature/u1"
    );
}

/// Granular RED: operator-facing copy for missing branch (matches integration acceptance).
#[test]
fn unit_resolve_chain_no_branch_includes_prd_acceptance_message() {
    // Given
    let (sessions_home, parent_id, repo) = tmp_sessions_parent_with_branch("no-branch", None);

    // When
    let err = resolve_chain_integration_base_ref_from_parent_session_on(
        &git_program(),
        &tddy_git::GitCli,
        &tddy_fs_testing::DiskFs,
        &sessions_home,
        &parent_id,
        &repo,
    )
    .expect_err("missing branch must error");
    let msg = err.to_string();
    let _ = fs::remove_dir_all(sessions_home.parent().unwrap());

    // Then
    assert!(
        msg.contains(
            "PRD acceptance copy: parent session must record a branch before chaining (operators: push or persist branch name)"
        ),
        "unexpected message: {msg}"
    );
}

/// Worktree bootstrap integration delegates to `setup_worktree_for_session_with_optional_chain_base`.
#[test]
fn unit_integrate_chain_bootstrap_skeleton_succeeds() {
    // Given
    let base = std::env::temp_dir().join(format!("tddy-chain-integ-skel-{}", std::process::id()));
    let _ = fs::remove_dir_all(&base);
    fs::create_dir_all(&base).unwrap();
    let repo = base.join("repo");
    init_repo_with_origin_feature_x(&repo);
    let repo_canon = repo.canonicalize().unwrap();

    let child_session_dir = base.join("sessions").join("child-session-001");
    fs::create_dir_all(&child_session_dir).unwrap();
    let cs = Changeset {
        name: Some("chain-child".into()),
        worktree_suggestion: Some("chain-child-wt".into()),
        branch_suggestion: Some("feature/child-from-chain".into()),
        ..Changeset::default()
    };
    write_changeset_on(&tddy_fs_testing::DiskFs, &child_session_dir, &cs).unwrap();

    // When / Then
    integrate_chain_base_into_session_worktree_bootstrap(
        &git_program(),
        &tddy_git::GitCli,
        &tddy_fs_testing::DiskFs,
        ChainParent {
            sessions_root: base.join("sessions-home").as_path(),
            parent_session_id: "parent-sid",
        },
        &child_session_dir,
        &repo_canon,
        "origin/feature/x",
    )
    .expect(
        "integrate_chain_base_into_session_worktree_bootstrap must succeed with valid git fixture",
    );

    let _ = fs::remove_dir_all(&base);
}
