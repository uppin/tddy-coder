//! Per-worktree launch scripts cached per host and repository (#host-launch 5/5):
//! one repository, however its clone URL is spelled, shares one set, in the tddy home's
//! host-level store. Feature:
//! docs/dev/1-WIP/2026-12-13-host-launch-worktree-overlay-prd.md

use std::sync::Arc;

use pretty_assertions::assert_eq;
use tddy_host_roster::LaunchScriptStore;
use tddy_host_roster_scripts::repo_key_for;

fn a_store() -> (tempfile::TempDir, LaunchScriptStore) {
    let dir = tempfile::tempdir().expect("a tddy home");
    (
        dir,
        LaunchScriptStore::new(Arc::new(tddy_fs_testing::DiskFs)),
    )
}

#[test]
fn every_spelling_of_one_clone_url_keys_the_same_repository() {
    // Given the spellings a clone of one repository arrives in
    let spellings = [
        "https://github.com/Org/Repo.git",
        "https://github.com/org/repo",
        "git@github.com:Org/Repo.git",
        "ssh://git@github.com/org/repo.git",
        "ssh://git@github.com/org/repo/",
    ];

    // Then every one keys the same repository
    for spelling in spellings {
        assert_eq!(repo_key_for(spelling), "github.com/org/repo", "{spelling}");
    }
}

#[test]
fn a_worktree_script_is_stored_for_its_host_and_repository_and_no_other() {
    // Given a worktree script put for one host and repository
    let (_dir, store) = a_store();
    let tddy_home = _dir.path();
    store
        .put_worktree_launch_script(
            tddy_home,
            "host-a",
            "github.com/org/repo",
            "repo-tool",
            "#!/bin/bash\necho repo",
            5,
        )
        .expect("the worktree script is put");

    // When the sets of its neighbours are read
    let own = store
        .worktree_launch_scripts(tddy_home, "host-a", "github.com/org/repo")
        .expect("its own set is read");
    let other_repo = store
        .worktree_launch_scripts(tddy_home, "host-a", "github.com/org/other")
        .expect("another repo's set is read");
    let other_host = store
        .worktree_launch_scripts(tddy_home, "host-b", "github.com/org/repo")
        .expect("another host's set is read");

    // Then only its own set holds it, with its hash
    assert_eq!(own.scripts.len(), 1);
    assert_eq!(own.scripts[0].name, "repo-tool");
    assert_eq!(
        own.scripts[0].sha256,
        tddy_host_roster_scripts::launch_script_sha256("#!/bin/bash\necho repo")
    );
    assert!(other_repo.scripts.is_empty());
    assert!(other_host.scripts.is_empty());
}

#[test]
fn a_worktree_script_survives_reopen_and_a_same_name_put_replaces_it() {
    // Given a worktree script put for a repository
    let (_dir, store) = a_store();
    let tddy_home = _dir.path();
    store
        .put_worktree_launch_script(
            tddy_home,
            "host-a",
            "github.com/org/repo",
            "repo-tool",
            "old",
            1,
        )
        .expect("the first body is put");

    // When it is put again and a new store reads the same dir
    store
        .put_worktree_launch_script(
            tddy_home,
            "host-a",
            "github.com/org/repo",
            "repo-tool",
            "new",
            2,
        )
        .expect("the second body is put");
    let reopened = LaunchScriptStore::new(Arc::new(tddy_fs_testing::DiskFs));
    let set = reopened
        .worktree_launch_scripts(tddy_home, "host-a", "github.com/org/repo")
        .expect("the set is read after reopen");

    // Then one script holds the new body
    assert_eq!(set.scripts.len(), 1);
    assert_eq!(set.scripts[0].body, "new");

    // And the host's own script set is a different set: nothing leaked into it
    let host_set = reopened
        .launch_scripts(tddy_home, "host-a")
        .expect("the host set is read");
    assert!(host_set.scripts.is_empty());
}
