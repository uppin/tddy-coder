//! Manifest discovery sees a `BUILD.yaml` that is a symlink to a file, as in a tree of links.

#![cfg(unix)]

use std::path::Path;

use tddy_build::discovery::discover_build_manifests_on;

const MANIFEST: &str =
    "schema_version: 1\ntargets:\n  - id: linked\n    config:\n      type: script\n      command: [\"true\"]\n";

/// A repository whose only manifest, `app/BUILD.yaml`, is a symlink to a file kept elsewhere.
fn a_repository_with_a_symlinked_manifest() -> tempfile::TempDir {
    let repo = tempfile::tempdir().expect("tempdir");
    let store = repo.path().join("store");
    std::fs::create_dir_all(&store).expect("mkdir store");
    std::fs::write(store.join("manifest.yaml"), MANIFEST).expect("write manifest");
    std::fs::create_dir_all(repo.path().join("app")).expect("mkdir app");
    std::os::unix::fs::symlink(
        store.join("manifest.yaml"),
        repo.path().join("app").join("BUILD.yaml"),
    )
    .expect("symlink");
    repo
}

fn target_ids(root: &Path) -> Vec<String> {
    discover_build_manifests_on(&tddy_fs_testing::DiskFs, root)
        .expect("discover")
        .into_iter()
        .flat_map(|(_, manifest)| manifest.targets)
        .map(|target| target.id)
        .collect()
}

#[test]
fn a_manifest_that_is_a_symlink_to_a_file_is_discovered() {
    // Given
    let repo = a_repository_with_a_symlinked_manifest();

    // When
    let ids = target_ids(repo.path());

    // Then
    assert_eq!(ids, vec!["linked".to_string()]);
}
