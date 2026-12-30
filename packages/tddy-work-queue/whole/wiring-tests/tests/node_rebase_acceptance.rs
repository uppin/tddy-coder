//! `rebase_onto` against real repositories, through the real git plumbing (`tddy-git`'s
//! `GitCli`): a clean rebase, a conflicting one (refused, with the rebase aborted), and a rebase
//! that runs in the worktree holding the branch rather than the repository's own checkout.

use tddy_work_queue::git_ops::rebase_onto;

fn init_repo_with_commit(dir: &std::path::Path) -> String {
    tddy_workspace_bins::git_stub::git_program()
        .command()
        .args(["init", "--quiet", "-b", "master"])
        .current_dir(dir)
        .status()
        .expect("git init");
    tddy_workspace_bins::git_stub::git_program()
        .command()
        .args(["config", "user.email", "test@test.com"])
        .current_dir(dir)
        .status()
        .expect("git config email");
    tddy_workspace_bins::git_stub::git_program()
        .command()
        .args(["config", "user.name", "Test"])
        .current_dir(dir)
        .status()
        .expect("git config name");
    let f = dir.join("file.txt");
    std::fs::write(&f, "initial").expect("write file");
    tddy_workspace_bins::git_stub::git_program()
        .command()
        .args(["add", "."])
        .current_dir(dir)
        .status()
        .expect("git add");
    tddy_workspace_bins::git_stub::git_program()
        .command()
        .args(["commit", "--quiet", "-m", "initial"])
        .current_dir(dir)
        .status()
        .expect("git commit");
    // Return HEAD sha
    let out = tddy_workspace_bins::git_stub::git_program()
        .command()
        .args(["rev-parse", "HEAD"])
        .current_dir(dir)
        .output()
        .expect("git rev-parse");
    String::from_utf8(out.stdout).unwrap().trim().to_string()
}

/// `rebase_onto_succeeds_for_clean_rebase` — a branch with no conflicting changes can be
/// cleanly rebased onto a new base.
#[test]
fn rebase_onto_succeeds_for_clean_rebase() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    init_repo_with_commit(root);
    // Record the initial commit as old_base
    let old_base_sha = {
        let out = tddy_workspace_bins::git_stub::git_program()
            .command()
            .args(["rev-parse", "HEAD"])
            .current_dir(root)
            .output()
            .unwrap();
        String::from_utf8(out.stdout).unwrap().trim().to_string()
    };

    // Create new_base branch (adds base.txt)
    tddy_workspace_bins::git_stub::git_program()
        .command()
        .args(["checkout", "-b", "new-base"])
        .current_dir(root)
        .status()
        .unwrap();
    std::fs::write(root.join("base.txt"), "base change").unwrap();
    tddy_workspace_bins::git_stub::git_program()
        .command()
        .args(["add", "."])
        .current_dir(root)
        .status()
        .unwrap();
    tddy_workspace_bins::git_stub::git_program()
        .command()
        .args(["commit", "--quiet", "-m", "new base change"])
        .current_dir(root)
        .status()
        .unwrap();

    // Create feature branch off old_base (adds feature.txt — no conflict with base.txt)
    tddy_workspace_bins::git_stub::git_program()
        .command()
        .args(["checkout", "-b", "feature", &old_base_sha])
        .current_dir(root)
        .status()
        .unwrap();
    std::fs::write(root.join("feature.txt"), "feature change").unwrap();
    tddy_workspace_bins::git_stub::git_program()
        .command()
        .args(["add", "."])
        .current_dir(root)
        .status()
        .unwrap();
    tddy_workspace_bins::git_stub::git_program()
        .command()
        .args(["commit", "--quiet", "-m", "feature change"])
        .current_dir(root)
        .status()
        .unwrap();

    // When — rebase feature onto new-base, replacing old_base as fork point
    let result = rebase_onto(
        &tddy_workspace_bins::git_stub::git_program(),
        &tddy_git::GitCli,
        root,
        "new-base",
        &old_base_sha,
        "feature",
    );

    assert!(
        result.is_ok(),
        "rebase_onto must succeed when there are no conflicts; got: {result:?}"
    );
}

/// `rebase_onto_returns_err_and_aborts_on_conflict` — when a rebase produces a conflict,
/// `rebase_onto` must return `Err` and leave the repo in a clean state (no in-progress rebase).
#[test]
fn rebase_onto_returns_err_and_aborts_on_conflict() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    init_repo_with_commit(root);

    let old_base_sha = {
        let out = tddy_workspace_bins::git_stub::git_program()
            .command()
            .args(["rev-parse", "HEAD"])
            .current_dir(root)
            .output()
            .unwrap();
        String::from_utf8(out.stdout).unwrap().trim().to_string()
    };

    // new-base changes file.txt (same file as feature will change → conflict)
    tddy_workspace_bins::git_stub::git_program()
        .command()
        .args(["checkout", "-b", "new-base"])
        .current_dir(root)
        .status()
        .unwrap();
    std::fs::write(root.join("file.txt"), "new base version").unwrap();
    tddy_workspace_bins::git_stub::git_program()
        .command()
        .args(["add", "."])
        .current_dir(root)
        .status()
        .unwrap();
    tddy_workspace_bins::git_stub::git_program()
        .command()
        .args(["commit", "--quiet", "-m", "new base version"])
        .current_dir(root)
        .status()
        .unwrap();

    // feature branch also changes file.txt differently → guaranteed conflict
    tddy_workspace_bins::git_stub::git_program()
        .command()
        .args(["checkout", "-b", "feature", &old_base_sha])
        .current_dir(root)
        .status()
        .unwrap();
    std::fs::write(root.join("file.txt"), "feature version").unwrap();
    tddy_workspace_bins::git_stub::git_program()
        .command()
        .args(["add", "."])
        .current_dir(root)
        .status()
        .unwrap();
    tddy_workspace_bins::git_stub::git_program()
        .command()
        .args(["commit", "--quiet", "-m", "feature version"])
        .current_dir(root)
        .status()
        .unwrap();

    // When — rebase with conflict
    let result = rebase_onto(
        &tddy_workspace_bins::git_stub::git_program(),
        &tddy_git::GitCli,
        root,
        "new-base",
        &old_base_sha,
        "feature",
    );

    // Then — must return Err
    assert!(
        result.is_err(),
        "rebase_onto must return Err on conflict; got Ok"
    );

    // …and no in-progress rebase must remain (git status clean enough to run git commands)
    let _status_out = tddy_workspace_bins::git_stub::git_program()
        .command()
        .args(["rebase", "--show-current-patch"])
        .current_dir(root)
        .output();
    // If rebase was properly aborted, `git rebase --show-current-patch` returns non-zero or
    // exits immediately. The real check: .git/rebase-merge must not exist.
    let rebase_merge_dir = root.join(".git").join("rebase-merge");
    let rebase_apply_dir = root.join(".git").join("rebase-apply");
    assert!(
        !rebase_merge_dir.exists() && !rebase_apply_dir.exists(),
        "git rebase state directories must be absent after rebase_onto returns Err; \
             rebase-merge: {}, rebase-apply: {}",
        rebase_merge_dir.exists(),
        rebase_apply_dir.exists()
    );
}

/// A repository whose own checkout stays on `master`, with `feature` checked out in a linked
/// worktree of its own — a node's worktree — forked from the initial commit, and `new-base` one
/// commit ahead of that fork point.
struct ANodeInItsOwnWorktree {
    _tmp: tempfile::TempDir,
    root: std::path::PathBuf,
    worktree: std::path::PathBuf,
    fork_point: String,
}

fn git_in(dir: &std::path::Path, args: &[&str]) -> String {
    let out = tddy_workspace_bins::git_stub::git_program()
        .command()
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap_or_else(|e| panic!("git {args:?}: {e}"));
    assert!(
        out.status.success(),
        "git {args:?} in {dir:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

fn a_node_in_its_own_worktree() -> ANodeInItsOwnWorktree {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("repo");
    std::fs::create_dir(&root).unwrap();
    let fork_point = init_repo_with_commit(&root);
    git_in(&root, &["checkout", "-q", "-b", "new-base"]);
    std::fs::write(root.join("base.txt"), "base change").unwrap();
    git_in(&root, &["add", "."]);
    git_in(&root, &["commit", "-q", "-m", "new base change"]);
    git_in(&root, &["checkout", "-q", "master"]);
    let worktree = tmp.path().join("node");
    git_in(
        &root,
        &[
            "worktree",
            "add",
            "-q",
            "-b",
            "feature",
            worktree.to_str().unwrap(),
            &fork_point,
        ],
    );
    std::fs::write(worktree.join("feature.txt"), "feature change").unwrap();
    git_in(&worktree, &["add", "."]);
    git_in(&worktree, &["commit", "-q", "-m", "feature change"]);
    ANodeInItsOwnWorktree {
        _tmp: tmp,
        root,
        worktree,
        fork_point,
    }
}

impl ANodeInItsOwnWorktree {
    fn tip(&self, reference: &str) -> String {
        git_in(&self.root, &["rev-parse", reference])
    }
}

#[test]
fn rebase_onto_runs_in_the_worktree_that_holds_the_branch() {
    // Given `feature` checked out in a node's own worktree, the repository's checkout on master
    let node = a_node_in_its_own_worktree();

    // When it is rebased onto new-base, from the repository
    let result = rebase_onto(
        &tddy_workspace_bins::git_stub::git_program(),
        &tddy_git::GitCli,
        &node.root,
        "new-base",
        &node.fork_point,
        "feature",
    );

    // Then it succeeds, the node's worktree holds the rebased branch with new-base's work on
    // disk, and the repository's own checkout is still on master
    assert!(result.is_ok(), "{result:?}");
    assert_eq!(
        git_in(&node.worktree, &["rev-parse", "HEAD~1"]),
        node.tip("new-base")
    );
    assert!(node.worktree.join("base.txt").exists());
    assert_eq!(
        git_in(&node.root, &["rev-parse", "--abbrev-ref", "HEAD"]),
        "master"
    );
}

#[test]
fn rebase_onto_refuses_a_dirty_node_worktree_and_leaves_it_untouched() {
    // Given `feature` in a node's own worktree with an uncommitted edit
    let node = a_node_in_its_own_worktree();
    std::fs::write(node.worktree.join("feature.txt"), "not committed").unwrap();
    let before = node.tip("feature");

    // When it is rebased onto new-base
    let result = rebase_onto(
        &tddy_workspace_bins::git_stub::git_program(),
        &tddy_git::GitCli,
        &node.root,
        "new-base",
        &node.fork_point,
        "feature",
    );

    // Then it is refused naming the uncommitted file, and neither the branch nor the edit moved
    let refusal = result
        .expect_err("a dirty worktree is not rebased")
        .to_string();
    assert!(refusal.contains("feature.txt"), "{refusal}");
    assert_eq!(node.tip("feature"), before);
    assert_eq!(
        std::fs::read_to_string(node.worktree.join("feature.txt")).unwrap(),
        "not committed"
    );
}
