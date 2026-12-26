//! A dist directory the test host deploys: complete with or without a nix loader closure.
//!
//! Binaries linked in a nix shell name `/nix/store` paths and must bring them along. Binaries Bazel
//! links name the system loader and have nothing to bring.

use std::path::Path;

use tddy_vm_testkit::recipes::{deployed_binaries, install_bundle_paths};
use tddy_vm_testkit::BuiltBinaries;

/// Writes every binary and install file a deployment needs, and no loader closure.
fn a_dist_directory() -> tempfile::TempDir {
    let dir = tempfile::tempdir().expect("a temporary directory");
    for name in deployed_binaries() {
        write(dir.path(), name);
    }
    for (_, staged_name) in install_bundle_paths() {
        write(dir.path(), staged_name);
    }
    dir
}

fn write(dir: &Path, name: &str) {
    std::fs::write(dir.join(name), name).expect("a file of the dist directory");
}

#[test]
fn a_dist_directory_without_a_loader_closure_is_complete() {
    // Given
    let dist = a_dist_directory();

    // When
    let built = BuiltBinaries::from_dist_dir(dist.path()).expect("a complete dist directory");

    // Then
    assert_eq!(built.loader_closure, None);
}

#[test]
fn a_dist_directory_with_a_loader_closure_carries_it() {
    // Given
    let dist = a_dist_directory();
    write(dist.path(), "nix-closure.tar.gz");

    // When
    let built = BuiltBinaries::from_dist_dir(dist.path()).expect("a complete dist directory");

    // Then
    assert_eq!(
        built.loader_closure,
        Some(dist.path().join("nix-closure.tar.gz"))
    );
}

#[test]
fn a_dist_directory_missing_a_binary_is_refused_and_the_binary_is_named() {
    // Given
    let dist = a_dist_directory();
    std::fs::remove_file(dist.path().join("tddy-daemon")).expect("the daemon was there");

    // When
    let Err(refused) = BuiltBinaries::from_dist_dir(dist.path()) else {
        panic!("an incomplete dist directory was accepted");
    };

    // Then
    assert!(refused.to_string().contains("tddy-daemon"), "{refused}");
}
