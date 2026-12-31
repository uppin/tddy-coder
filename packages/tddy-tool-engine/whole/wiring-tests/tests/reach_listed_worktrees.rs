//! An orchestrator's reach into another worktree over the real git listing: the reads are
//! `tddy-worktree-service`'s, which a deep module's own tests may not depend on.

use std::path::PathBuf;

use tddy_tool_engine::reach::{execute_in_reach_on, ReadReach};
use tddy_worktree_service::host_worktrees::GitHostWorktrees;

struct World {
    home: tempfile::TempDir,
    other: tempfile::TempDir,
}

impl World {
    fn new() -> Self {
        let world = Self {
            home: tempfile::tempdir().unwrap(),
            other: tempfile::tempdir().unwrap(),
        };
        std::fs::write(world.home.path().join("own.txt"), "own\n").unwrap();
        std::fs::write(world.other.path().join("theirs.txt"), "theirs\n").unwrap();
        world
    }

    fn reach(&self) -> ReadReach {
        ReadReach::new(
            self.home.path().canonicalize().unwrap(),
            vec![self.other.path().canonicalize().unwrap()],
        )
    }
}

#[tokio::test]
async fn a_git_ignored_file_in_another_worktree_is_refused() {
    let world = World::new();
    let worktree = tempfile::tempdir().unwrap();
    let root = worktree.path().canonicalize().unwrap();
    let git = |args: &[&str]| {
        assert!(tddy_workspace_bins::git_stub::git_program()
            .command()
            .args(args)
            .current_dir(&root)
            .output()
            .unwrap()
            .status
            .success());
    };
    git(&["init", "-q"]);
    std::fs::write(root.join(".git/info/exclude"), ".env\n").unwrap();
    std::fs::write(root.join(".env"), "TOKEN=1\n").unwrap();
    std::fs::write(root.join("code.rs"), "fn main() {}\n").unwrap();
    let reach = world.reach().with_worktrees(
        tddy_workspace_bins::git_stub::git_program(),
        vec![root.clone()],
    );
    let read = |path: PathBuf| {
        let reach = reach.clone();
        async move {
            execute_in_reach_on(
                &tddy_fs_testing::DiskFs,
                Some(&GitHostWorktrees),
                &reach,
                "Read",
                &serde_json::json!({ "path": path }).to_string(),
            )
            .await
        }
    };

    let ignored = read(root.join(".env")).await;
    let git_internal = read(root.join(".git/config")).await;
    let listed = read(root.join("code.rs")).await;

    assert!(ignored.is_error, "{}", ignored.result_json);
    assert!(git_internal.is_error, "{}", git_internal.result_json);
    assert!(!listed.is_error, "{}", listed.error_message);
}
