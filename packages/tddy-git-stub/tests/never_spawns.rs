//! The stub never starts a process: it is the git of a sandbox with no git, so a spawn would mean
//! reaching for a real one. This scans every source file under `src/` for the ways Rust starts one.

use std::fs;
use std::path::{Path, PathBuf};

mod support;

use support::crate_dir;

fn sources_under(dir: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            found.extend(sources_under(&path));
        } else if path.extension().is_some_and(|e| e == "rs") {
            found.push(path);
        }
    }
    found
}

/// The spellings of "start a process", assembled so this file does not contain them whole.
fn spawning_spellings() -> Vec<String> {
    [
        ["std::process", "::Command"],
        ["Command", "::new"],
        ["process::", "Command"],
        [".spawn", "("],
        [".exec", "("],
        ["libc::", "fork"],
    ]
    .iter()
    .map(|parts| parts.concat())
    .collect()
}

#[test]
fn no_source_file_starts_a_process() {
    // Given
    let sources = sources_under(&crate_dir().join("src"));
    let spellings = spawning_spellings();
    // When
    let offenders: Vec<String> = sources
        .iter()
        .flat_map(|path| {
            let text = fs::read_to_string(path).unwrap();
            spellings
                .iter()
                .filter(|s| text.contains(s.as_str()))
                .map(|s| format!("{} contains `{s}`", path.display()))
                .collect::<Vec<_>>()
        })
        .collect();
    // Then
    assert!(offenders.is_empty(), "{}", offenders.join("\n"));
}

#[test]
fn the_scan_covers_the_whole_source_tree() {
    // Given / When
    let sources = sources_under(&crate_dir().join("src"));
    // Then
    assert!(sources.iter().any(|p| p.ends_with("lib.rs")));
    assert!(sources.iter().any(|p| p.ends_with("commands/worktree.rs")));
}
