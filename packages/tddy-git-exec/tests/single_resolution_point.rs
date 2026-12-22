//! Every git spawn in the workspace's production sources goes through `tddy_git_exec`
//! (`#bazel-rust-2` 3/19): no `Command::new("git")` in any `packages/*/src` outside this crate.

use std::fs;
use std::path::{Path, PathBuf};

const DIRECT_SPAWN: &str = "Command::new(\"git\")";

fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap()
}

fn rust_sources_under(dir: &Path, found: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            rust_sources_under(&path, found);
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            found.push(path);
        }
    }
}

fn production_sources_of_every_crate_but_this_one(root: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    for package in fs::read_dir(root.join("packages")).unwrap() {
        let package = package.unwrap().path();
        let src = package.join("src");
        if package.ends_with("tddy-git-exec") || !src.is_dir() {
            continue;
        }
        rust_sources_under(&src, &mut found);
    }
    found
}

#[test]
fn the_scan_reads_the_other_crates_sources() {
    // Given
    let root = workspace_root();
    // When
    let sources = production_sources_of_every_crate_but_this_one(&root);
    // Then
    assert!(
        sources
            .iter()
            .any(|p| p.ends_with("packages/tddy-git/src/lib.rs")),
        "the scan read {} files and missed tddy-git/src/lib.rs",
        sources.len()
    );
}

#[test]
fn no_crate_but_this_one_spawns_git_directly() {
    // Given
    let root = workspace_root();
    // When
    let offenders: Vec<String> = production_sources_of_every_crate_but_this_one(&root)
        .into_iter()
        .filter(|p| fs::read_to_string(p).unwrap().contains(DIRECT_SPAWN))
        .map(|p| p.strip_prefix(&root).unwrap().display().to_string())
        .collect();
    // Then
    assert!(
        offenders.is_empty(),
        "{} files spawn git with {DIRECT_SPAWN} instead of tddy_git_exec::git_command():\n{}",
        offenders.len(),
        offenders.join("\n")
    );
}
