//! Contract tests for `tddy-desktop`'s Bazel `build.rs` staging helper.
//!
//! `tauri-build 2.7.4` walks ancestors of `OUT_DIR` looking for `"build"` and writes generated
//! permission/schema files relative to `CARGO_MANIFEST_DIR`. These tests pin the cargo-neutral
//! detection, writable staging layout, and ACL output copy-back contract.

use std::fs;
use std::path::{Path, PathBuf};

use tddy_desktop::build_staging::{
    copy_acl_outputs_back, needs_bazel_staging, stage_manifest_dir, StagedTauriDirs,
};

struct ManifestFixture {
    root: tempfile::TempDir,
    manifest_dir: PathBuf,
    out_dir: PathBuf,
}

fn a_manifest_fixture() -> ManifestFixture {
    let root = tempfile::tempdir().expect("temp dir for tauri manifest fixture");
    let manifest_dir = root.path().join("src-tauri");
    let out_dir = root.path().join("bazel-out").join("tddy-desktop.out_dir");

    fs::create_dir_all(manifest_dir.join("capabilities")).expect("create capabilities dir");
    fs::create_dir_all(manifest_dir.join("icons")).expect("create icons dir");
    fs::create_dir_all(&out_dir).expect("create real out_dir");

    fs::write(
        manifest_dir.join("Cargo.toml"),
        "[package]\nname = \"tddy-desktop\"\nversion = \"0.1.0\"\n",
    )
    .expect("write Cargo.toml");
    fs::write(
        manifest_dir.join("tauri.conf.json"),
        "{\"productName\": \"Tddy Desktop\"}\n",
    )
    .expect("write tauri.conf.json");
    fs::write(
        manifest_dir.join("capabilities").join("default.json"),
        "{\"identifier\": \"default\", \"windows\": [\"main\"]}\n",
    )
    .expect("write capabilities/default.json");
    fs::write(manifest_dir.join("icons").join("icon.png"), b"png-bytes")
        .expect("write icons/icon.png");

    ManifestFixture {
        root,
        manifest_dir,
        out_dir,
    }
}

trait StagedDirsAssertions {
    fn assert_lives_under(&self, root: &Path) -> &Self;
    fn assert_out_dir_has_build_ancestor(&self) -> &Self;
    fn assert_staged_file_matches(&self, rel: &str, expected: &[u8]) -> &Self;
}

impl StagedDirsAssertions for StagedTauriDirs {
    fn assert_lives_under(&self, root: &Path) -> &Self {
        assert!(
            self.work_dir.starts_with(root),
            "expected work_dir {} to live under {}",
            self.work_dir.display(),
            root.display()
        );
        assert!(
            self.staged_out_dir.starts_with(root),
            "expected staged_out_dir {} to live under {}",
            self.staged_out_dir.display(),
            root.display()
        );
        self
    }

    fn assert_out_dir_has_build_ancestor(&self) -> &Self {
        let has_build_ancestor = self
            .staged_out_dir
            .parent()
            .expect("staged_out_dir has a parent")
            .ancestors()
            .any(|ancestor| ancestor.file_name().and_then(|n| n.to_str()) == Some("build"));
        assert!(
            has_build_ancestor,
            "expected staged_out_dir {} to have a `build` ancestor for tauri-build",
            self.staged_out_dir.display()
        );
        assert!(
            self.staged_out_dir.is_dir(),
            "expected staged_out_dir {} to exist as a directory",
            self.staged_out_dir.display()
        );
        self
    }

    fn assert_staged_file_matches(&self, rel: &str, expected: &[u8]) -> &Self {
        let staged = self.work_dir.join(rel);
        let actual = fs::read(&staged)
            .unwrap_or_else(|err| panic!("expected staged file {}: {err}", staged.display()));
        assert_eq!(actual, expected, "staged file {rel} content mismatch");
        self
    }
}

#[test]
fn recognizes_cargo_out_dir_with_a_build_ancestor_as_needing_no_staging() {
    // Given a Cargo-shaped OUT_DIR under target/debug/build/<crate>-<hash>/out
    let cargo_out_dir = Path::new("/workspace/target/debug/build/tddy-desktop-1a2b3c4d/out");

    // When checking whether Bazel staging is required
    let needs_staging = needs_bazel_staging(cargo_out_dir);

    // Then Cargo builds run in place without staging
    assert!(!needs_staging);
}

#[test]
fn recognizes_bazel_out_dir_without_a_build_ancestor_as_needing_staging() {
    // Given a Bazel cargo_build_script OUT_DIR with no `build` directory component
    let bazel_out_dir = Path::new(
        "/execroot/_main/bazel-out/darwin_arm64-fastbuild/bin/packages/tddy-desktop/src-tauri/tddy-desktop-build-script.out_dir",
    );

    // When checking whether Bazel staging is required
    let needs_staging = needs_bazel_staging(bazel_out_dir);

    // Then Bazel builds request a Cargo-shaped staging directory
    assert!(needs_staging);
}

#[test]
fn stages_manifest_config_capabilities_and_icons_into_a_writable_build_layout() {
    // Given a tddy-desktop manifest directory and a Bazel OUT_DIR
    let fixture = a_manifest_fixture();

    // When staging the manifest directory for tauri-build
    let staged = stage_manifest_dir(&fixture.manifest_dir, &fixture.out_dir)
        .expect("stage_manifest_dir succeeds");

    // Then all required manifest inputs live under OUT_DIR alongside a `build`-ancestor out dir
    staged
        .assert_lives_under(&fixture.out_dir)
        .assert_out_dir_has_build_ancestor()
        .assert_staged_file_matches(
            "Cargo.toml",
            b"[package]\nname = \"tddy-desktop\"\nversion = \"0.1.0\"\n",
        )
        .assert_staged_file_matches("tauri.conf.json", b"{\"productName\": \"Tddy Desktop\"}\n")
        .assert_staged_file_matches(
            "capabilities/default.json",
            b"{\"identifier\": \"default\", \"windows\": [\"main\"]}\n",
        )
        .assert_staged_file_matches("icons/icon.png", b"png-bytes");
}

#[test]
fn stages_the_workspace_manifest_above_the_staged_manifest_that_inherits_from_it() {
    // Given a package in a workspace whose manifest holds the versions the package inherits
    let fixture = a_manifest_fixture();
    let workspace_manifest =
        b"[workspace]\nmembers = [\"src-tauri\"]\n\n[workspace.dependencies]\nrstest = \"0.24\"\n";
    fs::write(fixture.root.path().join("Cargo.toml"), workspace_manifest)
        .expect("write the workspace manifest");

    // When staging the manifest directory for tauri-build
    let staged = stage_manifest_dir(&fixture.manifest_dir, &fixture.out_dir)
        .expect("stage_manifest_dir succeeds");

    // Then the workspace manifest sits above the staged one, where `workspace = true` is resolved from
    staged.assert_staged_file_matches("../Cargo.toml", workspace_manifest);
}

#[test]
fn leaves_the_source_manifest_directory_untouched_when_staging() {
    // Given a manifest directory and a Bazel OUT_DIR
    let fixture = a_manifest_fixture();

    // When staging the manifest directory and writing generated files inside work_dir
    let staged = stage_manifest_dir(&fixture.manifest_dir, &fixture.out_dir)
        .expect("stage_manifest_dir succeeds");
    fs::create_dir_all(staged.work_dir.join("permissions/autogenerated"))
        .expect("create staged permissions dir");
    fs::write(
        staged
            .work_dir
            .join("permissions/autogenerated/commands.toml"),
        "identifier = \"allow-tddy-rpc-connect\"\n",
    )
    .expect("write staged generated permission file");

    // Then the original source manifest directory contains no generated files
    assert!(!fixture.manifest_dir.join("permissions").exists());
    assert!(!fixture.manifest_dir.join("gen").exists());
}

#[test]
fn copies_generated_acl_outputs_back_into_the_real_out_dir() {
    // Given generated ACL JSON files produced inside a staged OUT_DIR
    let temp = tempfile::tempdir().expect("temp dir");
    let staged_out_dir = temp.path().join("stage/build/tddy-desktop/out");
    let real_out_dir = temp.path().join("real_out_dir");
    fs::create_dir_all(staged_out_dir.join("nested")).expect("create staged out dir");
    fs::create_dir_all(&real_out_dir).expect("create real out dir");

    fs::write(
        staged_out_dir.join("acl-manifests.json"),
        "{\"app\": true}\n",
    )
    .expect("write acl-manifests.json");
    fs::write(
        staged_out_dir.join("capabilities.json"),
        "{\"default\": {}}\n",
    )
    .expect("write capabilities.json");
    fs::write(
        staged_out_dir.join("allowed-commands.json"),
        "[\"tddy_rpc_connect\"]\n",
    )
    .expect("write allowed-commands.json");
    fs::write(staged_out_dir.join("nested/extra.json"), "{\"ok\": 1}\n")
        .expect("write nested/extra.json");

    // When copying generated outputs back into the real OUT_DIR
    let copied =
        copy_acl_outputs_back(&staged_out_dir, &real_out_dir).expect("copy_acl_outputs_back");

    // Then every relative path is reported in sorted order and matches byte-for-byte in real_out_dir
    assert_eq!(
        copied,
        vec![
            PathBuf::from("acl-manifests.json"),
            PathBuf::from("allowed-commands.json"),
            PathBuf::from("capabilities.json"),
            PathBuf::from("nested/extra.json"),
        ]
    );
    assert_eq!(
        fs::read_to_string(real_out_dir.join("acl-manifests.json")).unwrap(),
        "{\"app\": true}\n"
    );
    assert_eq!(
        fs::read_to_string(real_out_dir.join("capabilities.json")).unwrap(),
        "{\"default\": {}}\n"
    );
    assert_eq!(
        fs::read_to_string(real_out_dir.join("allowed-commands.json")).unwrap(),
        "[\"tddy_rpc_connect\"]\n"
    );
    assert_eq!(
        fs::read_to_string(real_out_dir.join("nested/extra.json")).unwrap(),
        "{\"ok\": 1}\n"
    );
}
