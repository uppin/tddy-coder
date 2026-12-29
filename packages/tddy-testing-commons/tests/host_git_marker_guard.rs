//! No test runs the host git unannounced (`#bazel-rust-2` 8/19): a test source that spawns git
//! directly with `Command::new("git")` must carry a `host_git_until(` marker naming the stub node that
//! moves it. The last stub node (`git-stub-merge`) makes this strict: no marker, no direct spawn,
//! and the only host git left is the named real-git interop set, held to its list call site for call
//! site.

use std::fs;
use std::path::{Path, PathBuf};

use tddy_testing_commons::git_stub::REAL_GIT_INTEROP_TESTS;

const DIRECT_SPAWN: &str = "Command::new(\"git\")";
const MARKER: &str = "host_git_until(";
const INTEROP_CALL: &str = "real_git_interop(";
const INTEROP_FILE: &str = "real_git_interop.rs";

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

/// Every `packages/*/tests/**/*.rs` of the workspace, and those of the parts a package keeps
/// under `whole/` (`whole/tests`, `whole/<part>/tests`).
fn test_sources(root: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    for package in fs::read_dir(root.join("packages")).unwrap() {
        let package = package.unwrap().path();
        rust_files_under(&package.join("tests"), &mut found);
        let whole = package.join("whole");
        rust_files_under(&whole.join("tests"), &mut found);
        if let Ok(parts) = fs::read_dir(&whole) {
            for part in parts {
                let part = part.unwrap().path();
                if !part.ends_with("tests") {
                    rust_files_under(&part.join("tests"), &mut found);
                }
            }
        }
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

/// Every `packages/*/src/**/*.rs` outside `tddy-git-exec`, the one resolution point.
fn production_sources(root: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    for package in fs::read_dir(root.join("packages")).unwrap() {
        let package = package.unwrap().path();
        if package.ends_with("tddy-git-exec") {
            continue;
        }
        rust_files_under(&package.join("src"), &mut found);
    }
    found
}

#[test]
fn no_test_runs_the_host_git_and_no_marker_remains() {
    // Given
    let root = workspace_root();
    let this_guard = root.join("packages/tddy-testing-commons/tests/host_git_marker_guard.rs");
    let the_helper = root.join("packages/tddy-testing-commons/src/git_stub.rs");
    // When
    let offenders: Vec<String> = test_sources(&root)
        .into_iter()
        .chain(production_sources(&root))
        .filter(|p| *p != this_guard && *p != the_helper)
        // Names the literal to scan sources for; it spawns nothing.
        .filter(|p| !p.ends_with("tddy-git-exec/tests/single_resolution_point.rs"))
        .filter(|p| {
            let text = fs::read_to_string(p).unwrap();
            text.contains(DIRECT_SPAWN) || text.contains(MARKER)
        })
        .map(|p| p.strip_prefix(&root).unwrap().display().to_string())
        .collect();
    // Then
    assert!(
        offenders.is_empty(),
        "{} files still spawn git directly or carry a {MARKER}…) marker — after #bazel-rust-2 16/19 \
         every test runs the stub and only tddy-git-exec names git:\n{}",
        offenders.len(),
        offenders.join("\n")
    );
}

/// One `real_git_interop` call: where it is, the name it passes, and the function it is in.
#[derive(Debug)]
struct InteropCall {
    file: String,
    name: String,
    enclosing_fn: String,
}

/// The name of the last `fn <name>` declared before `offset` in `text`.
fn enclosing_fn(text: &str, offset: usize) -> String {
    let before = &text[..offset];
    let start = before.rfind("fn ").map(|at| at + 3).unwrap_or(offset);
    before[start..]
        .chars()
        .take_while(|c| c.is_alphanumeric() || *c == '_')
        .collect()
}

fn interop_calls_in(root: &Path, file: &Path) -> Vec<InteropCall> {
    let text = fs::read_to_string(file).unwrap();
    text.match_indices(INTEROP_CALL)
        .filter_map(|(offset, _)| {
            // rustfmt may put the name on a line of its own; a call passes a string literal
            let argument = text[offset + INTEROP_CALL.len()..].trim_start();
            let name = argument.strip_prefix('"')?;
            Some(InteropCall {
                file: file.strip_prefix(root).unwrap().display().to_string(),
                name: name[..name.find('"').unwrap()].to_string(),
                enclosing_fn: enclosing_fn(&text, offset),
            })
        })
        .collect()
}

#[test]
fn the_real_git_interop_set_lives_in_its_own_files_and_is_exactly_its_list() {
    // Given — every source but this guard, the helper that defines the set and the helper's own
    // tests (which stand a fake `git` on `PATH` and call it with names inside and outside the set)
    let root = workspace_root();
    let this_guard = root.join("packages/tddy-testing-commons/tests/host_git_marker_guard.rs");
    let the_definition = root.join("packages/tddy-workspace-bins/src/git_stub.rs");
    let the_helpers_tests = root.join("packages/tddy-testing-commons/tests/git_stub.rs");
    // When
    let calls: Vec<InteropCall> = test_sources(&root)
        .into_iter()
        .chain(production_sources(&root))
        .filter(|p| *p != this_guard && *p != the_definition && *p != the_helpers_tests)
        .flat_map(|p| interop_calls_in(&root, &p))
        .collect();
    // Then — only in files named for the set
    let misplaced: Vec<&InteropCall> = calls
        .iter()
        .filter(|call| !call.file.ends_with(INTEROP_FILE))
        .collect();
    assert!(
        misplaced.is_empty(),
        "real_git_interop is called outside a {INTEROP_FILE}: {misplaced:#?}"
    );
    // And — each call is made by the test it names
    let borrowed: Vec<&InteropCall> = calls
        .iter()
        .filter(|call| call.name != call.enclosing_fn)
        .collect();
    assert!(
        borrowed.is_empty(),
        "a real_git_interop call names another test than the one it is in: {borrowed:#?}"
    );
    // And — the call sites are the list, each once
    let mut called: Vec<&str> = calls.iter().map(|call| call.name.as_str()).collect();
    called.sort_unstable();
    let mut listed: Vec<&str> = REAL_GIT_INTEROP_TESTS.to_vec();
    listed.sort_unstable();
    assert_eq!(
        called, listed,
        "the real_git_interop call sites and REAL_GIT_INTEROP_TESTS differ"
    );
}
