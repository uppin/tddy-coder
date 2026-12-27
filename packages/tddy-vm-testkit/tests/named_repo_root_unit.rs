//! The repository the test kit keeps its images under, when somebody names it.
//!
//! Bazel compiles this crate in a sandbox that is gone when the tests run, so the path compiled in names
//! nothing. `TDDY_VM_REPO_ROOT` says where the repository is.

use std::path::{Path, PathBuf};

use tddy_vm_testkit::layout::repo_root_from;

const COMPILED_IN: &str = "/sandbox/execroot/_main/packages/tddy-vm-testkit";

#[test]
fn a_named_repository_root_wins_over_the_path_compiled_in() {
    // When
    let root = repo_root_from(Some("/work/tddy-coder".as_ref()), Path::new(COMPILED_IN));

    // Then
    assert_eq!(root, PathBuf::from("/work/tddy-coder"));
}

#[test]
fn without_a_name_the_root_is_two_directories_above_the_crate() {
    // When
    let root = repo_root_from(None, Path::new("/repo/packages/tddy-vm-testkit"));

    // Then
    assert_eq!(root, PathBuf::from("/repo"));
}
