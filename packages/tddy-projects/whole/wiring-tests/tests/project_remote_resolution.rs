//! How a project's integration base ref and remote name resolve from a real repository: the
//! main worktree's upstream first, then the project row, then `origin`.

use std::fs;
use std::path::{Path, PathBuf};

use tddy_projects::project_storage::{
    effective_integration_base_ref_for_project, effective_remote_name_for_project,
};

fn git(cwd: &Path, args: &[&str]) {
    let st = tddy_workspace_bins::git_stub::command()
        .current_dir(cwd)
        .args(args)
        .status()
        .unwrap_or_else(|e| panic!("git {args:?} in {cwd:?}: {e}"));
    assert!(st.success(), "git {args:?} failed in {cwd:?}");
}

/// A source repo whose only mainline branch is `mainline`, and a clone of it carrying
/// remote-tracking `origin/*` refs.
fn a_cloned_repo(dir: &Path, mainline: &str) -> (PathBuf, PathBuf) {
    let source = dir.join("src");
    fs::create_dir_all(&source).unwrap();
    git(&source, &["init", "-b", mainline]);
    git(&source, &["config", "user.email", "t@e.st"]);
    git(&source, &["config", "user.name", "t"]);
    fs::write(source.join("README.md"), "x\n").unwrap();
    git(&source, &["add", "README.md"]);
    git(&source, &["commit", "-m", "init"]);
    let clone = dir.join("clone");
    git(
        dir,
        &["clone", source.to_str().unwrap(), clone.to_str().unwrap()],
    );
    (source, clone)
}

/// A projects directory holding one project row for `clone`, with no stored default branch and
/// the given `remote_name`.
fn a_projects_dir_with(
    dir: &Path,
    project_id: &str,
    source: &Path,
    clone: &Path,
    remote_name: Option<&str>,
) -> PathBuf {
    let projects_dir = dir.join("projects");
    fs::create_dir_all(&projects_dir).unwrap();
    let remote_line = remote_name
        .map(|name| format!("  remote_name: \"{name}\"\n"))
        .unwrap_or_default();
    let yaml = format!(
        "projects:\n- project_id: \"{project_id}\"\n  name: \"n\"\n  git_url: \"{}\"\n  main_repo_path: \"{}\"\n{remote_line}",
        source.to_str().unwrap(),
        clone.to_str().unwrap()
    );
    fs::write(projects_dir.join("projects.yaml"), yaml).unwrap();
    projects_dir
}

fn remote_name_of(projects_dir: &Path, project_id: &str, clone: &Path) -> String {
    effective_remote_name_for_project(
        &tddy_workspace_bins::git_stub::git_program(),
        &tddy_git::GitCli,
        &tddy_fs_testing::DiskFs,
        projects_dir,
        project_id,
        clone,
    )
    .unwrap()
}

/// Legacy `projects.yaml` without `main_branch_ref` resolves its default **live** from the
/// repository (legacy-only probe), not from a hardcoded constant.
#[test]
fn legacy_project_without_base_ref_resolves_live_from_repository() {
    // Given a repo whose only mainline branch is `main`, and a row with no stored default
    let temp = tempfile::tempdir().unwrap();
    let (source, clone) = a_cloned_repo(temp.path(), "main");
    let projects_dir = a_projects_dir_with(temp.path(), "p-legacy", &source, &clone, None);

    // When
    let eff = effective_integration_base_ref_for_project(
        &tddy_workspace_bins::git_stub::git_program(),
        &tddy_git::GitCli,
        &tddy_fs_testing::DiskFs,
        &projects_dir,
        "p-legacy",
    )
    .unwrap();

    // Then
    assert_eq!(eff, "origin/main");
}

#[test]
fn effective_remote_name_prefers_the_main_worktree_upstream() {
    // Given — main worktree upstream is `upstream`, project config says `fork`
    let temp = tempfile::tempdir().unwrap();
    let (source, clone) = a_cloned_repo(temp.path(), "master");
    git(&clone, &["remote", "rename", "origin", "upstream"]);
    git(
        &clone,
        &["branch", "--set-upstream-to=upstream/master", "master"],
    );
    let projects_dir = a_projects_dir_with(temp.path(), "p-up", &source, &clone, Some("fork"));

    // When
    let remote = remote_name_of(&projects_dir, "p-up", &clone);

    // Then — the main worktree upstream wins over the project config
    assert_eq!(remote, "upstream");
}

#[test]
fn effective_remote_name_falls_back_to_project_config_when_no_upstream() {
    // Given — a detached HEAD, so `@{upstream}` is unreadable; project config names `fork`
    let temp = tempfile::tempdir().unwrap();
    let (source, clone) = a_cloned_repo(temp.path(), "main");
    git(&clone, &["checkout", "--detach", "main"]);
    let projects_dir = a_projects_dir_with(temp.path(), "p-cfg", &source, &clone, Some("fork"));

    // When
    let remote = remote_name_of(&projects_dir, "p-cfg", &clone);

    // Then — the project config supplies the remote
    assert_eq!(remote, "fork");
}

#[test]
fn effective_remote_name_falls_back_to_origin_when_neither_signal_present() {
    // Given — no upstream and no `remote_name` in config
    let temp = tempfile::tempdir().unwrap();
    let (source, clone) = a_cloned_repo(temp.path(), "main");
    git(&clone, &["checkout", "--detach", "main"]);
    let projects_dir = a_projects_dir_with(temp.path(), "p-fb", &source, &clone, None);

    // When
    let remote = remote_name_of(&projects_dir, "p-fb", &clone);

    // Then — `origin` is the last-resort fallback
    assert_eq!(remote, "origin");
}
