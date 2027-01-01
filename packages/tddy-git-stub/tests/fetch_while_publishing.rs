//! A fetch or a clone of a repository somebody is committing to brings whole commits: whatever ref it
//! writes, the objects behind it came along. Real git guarantees this, and the session syncer relies
//! on it — the daemon publishes the session's WIP commit while the syncer fetches it.

mod support;

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

use support::{stub_git, FIXED_IDENTITY};

/// The ref the publisher keeps moving. A branch, so that a clone takes it too.
const PUBLISHED: &str = "refs/heads/wip";
/// How many times each test fetches or clones while commits keep arriving.
const ROUNDS: usize = 10;

/// Run the stub git in `cwd`; its stdout, or a panic with what it said.
fn git(cwd: &Path, args: &[&str]) -> String {
    let outcome = stub_git(cwd, FIXED_IDENTITY, args);
    assert_eq!(
        outcome.code, 0,
        "git {args:?} in {cwd:?} failed: {}",
        outcome.stderr
    );
    outcome.stdout.trim().to_string()
}

/// Commit `content` on top of `base` and move [`PUBLISHED`] to it, without touching HEAD.
fn publish(repo: &Path, base: &str, content: &str) {
    std::fs::write(repo.join("work.txt"), content).unwrap();
    git(repo, &["add", "work.txt"]);
    let tree = git(repo, &["write-tree"]);
    let commit = git(repo, &["commit-tree", &tree, "-p", base, "-m", "wip"]);
    git(repo, &["update-ref", PUBLISHED, &commit]);
}

/// Run `read` [`ROUNDS`] times against a repository that publishes commits all the while.
fn while_commits_keep_arriving(read: impl Fn(&Path, &Path)) {
    let root = tempfile::tempdir().unwrap();
    let repo = root.path().join("repo");
    std::fs::create_dir(&repo).unwrap();
    git(&repo, &["init", "-q"]);
    std::fs::write(repo.join("base.txt"), "base\n").unwrap();
    git(&repo, &["add", "base.txt"]);
    git(&repo, &["commit", "-q", "-m", "base"]);
    let base = git(&repo, &["rev-parse", "HEAD"]);
    publish(&repo, &base, "0\n");

    let done = AtomicBool::new(false);
    std::thread::scope(|scope| {
        // Ends the publisher also when `read` panics; the scope would wait for it for ever.
        struct Finished<'a>(&'a AtomicBool);
        impl Drop for Finished<'_> {
            fn drop(&mut self) {
                self.0.store(true, Ordering::SeqCst);
            }
        }
        let _finished = Finished(&done);
        scope.spawn(|| {
            for n in 1.. {
                if done.load(Ordering::SeqCst) {
                    break;
                }
                publish(&repo, &base, &format!("{n}\n"));
            }
        });
        for round in 0..ROUNDS {
            read(&repo, &root.path().join(format!("copy-{round}")));
        }
    });
}

#[test]
fn a_fetched_ref_names_a_commit_that_came_with_it() {
    while_commits_keep_arriving(|repo, mirror| {
        // Given an empty mirror of a repository that is being published to
        std::fs::create_dir(mirror).unwrap();
        git(mirror, &["init", "-q"]);
        // When it fetches the published ref
        let refspec = format!("+{PUBLISHED}:refs/tddy/wip");
        git(mirror, &["fetch", "-q", repo.to_str().unwrap(), &refspec]);
        // Then the mirror holds that commit, its parent and its files
        git(mirror, &["reset", "-q", "--hard", "refs/tddy/wip^"]);
        git(mirror, &["reset", "-q", "--hard", "refs/tddy/wip"]);
    });
}

#[test]
fn a_cloned_branch_names_a_commit_that_came_with_it() {
    while_commits_keep_arriving(|repo, copy| {
        // Given a repository that is being published to
        // When it is cloned
        let parent = copy.parent().unwrap();
        git(
            parent,
            &[
                "clone",
                "-q",
                repo.to_str().unwrap(),
                copy.to_str().unwrap(),
            ],
        );
        // Then the clone holds the branch's commit, its parent and its files
        git(copy, &["reset", "-q", "--hard", "origin/wip^"]);
        git(copy, &["reset", "-q", "--hard", "origin/wip"]);
    });
}
