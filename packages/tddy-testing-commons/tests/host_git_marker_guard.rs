//! No test runs the host git unannounced (`#bazel-rust-2` 8/19): a test source that spawns git
//! directly with `Command::new("git")` must carry a `host_git_until(` marker naming the stub node that
//! moves it. The last stub node (`git-stub-merge`) makes this strict: no marker, no direct spawn.

use std::fs;
use std::path::{Path, PathBuf};

const DIRECT_SPAWN: &str = "Command::new(\"git\")";
const MARKER: &str = "host_git_until(";

fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap()
}

fn rust_files_under(dir: &Path, found: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries {
        let path = entry.unwrap().path();
        if path.is_dir() {
            rust_files_under(&path, found);
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            found.push(path);
        }
    }
}

/// Every `packages/*/tests/**/*.rs` of the workspace.
fn test_sources(root: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    for package in fs::read_dir(root.join("packages")).unwrap() {
        rust_files_under(&package.unwrap().path().join("tests"), &mut found);
    }
    found
}

#[test]
fn the_scan_reads_the_workspace_test_sources() {
    // Given
    let root = workspace_root();
    // When
    let sources = test_sources(&root);
    // Then
    assert!(
        sources
            .iter()
            .any(|p| p.ends_with("packages/tddy-git/tests/branch_worktree_resolution.rs")),
        "the scan read {} files and missed tddy-git's branch_worktree_resolution.rs",
        sources.len()
    );
}

#[test]
fn every_test_that_spawns_git_directly_names_the_node_that_moves_it() {
    // Given
    let root = workspace_root();
    // When
    let unmarked: Vec<String> = test_sources(&root)
        .into_iter()
        .filter(|p| {
            let text = fs::read_to_string(p).unwrap();
            text.contains(DIRECT_SPAWN)
                && !text.contains(MARKER)
                // Names the literal to scan sources for; it spawns nothing.
                && !p.ends_with("tddy-git-exec/tests/single_resolution_point.rs")
        })
        .map(|p| p.strip_prefix(&root).unwrap().display().to_string())
        .collect();
    // Then
    assert!(
        unmarked.is_empty(),
        "{} test sources spawn git with {DIRECT_SPAWN} and no {MARKER}\"<node>\") marker — use \
         tddy_testing_commons::git_stub::command(), or mark the test with the stub node that moves it:\n{}",
        unmarked.len(),
        unmarked.join("\n")
    );
}
