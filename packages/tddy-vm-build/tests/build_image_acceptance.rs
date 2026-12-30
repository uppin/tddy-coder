//! build_vm_image acceptance test — gated on qemu-img availability.

use std::path::PathBuf;
use std::sync::Arc;
use tddy_build::TddyBuildEngine;
use tddy_vm::build::build_vm_image;
use tempfile::tempdir;

fn qemu_img_available() -> bool {
    std::process::Command::new("qemu-img")
        .arg("--version")
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

#[tokio::test]
async fn build_vm_image_produces_qcow2() {
    // A missing qemu-img is a failure, never a skip: this test's subject is what the tool does.
    assert!(
        qemu_img_available(),
        "qemu-img must be on PATH (the nix dev shell ships it); refusing to skip"
    );

    // Given — a staged repo with a raw image and a BUILD.yaml
    let dir = tempdir().unwrap();
    let repo_root = dir.path();

    // Stage a 1 MiB zero-filled raw disk image
    let images_dir = repo_root.join("build/br-out/images");
    std::fs::create_dir_all(&images_dir).unwrap();
    std::fs::write(images_dir.join("rootfs.ext4"), vec![0u8; 1024 * 1024]).unwrap();

    // Write a BUILD.yaml with a qemu_disk_image target
    let build_yaml = "schema_version: 1\ntargets:\n  - id: \"qemu-minimal:qcow2\"\n    config:\n      type: qemu_disk_image\n      input: build/br-out/images/rootfs.ext4\n      srcs: [\"build/br-out/images/rootfs.ext4\"]\n";
    std::fs::write(repo_root.join("BUILD.yaml"), build_yaml).unwrap();

    // When — build_vm_image is called with the staged target
    let engine = Arc::new(TddyBuildEngine::plain(
        tddy_fs_testing::disk_fs(),
        std::sync::Arc::new(tddy_task::TaskRegistryFactory),
        std::sync::Arc::new(tddy_actions::ProcessRuntime),
        std::sync::Arc::new(tddy_actions::tool::ProcessToolHost::new(
            tddy_fs_testing::disk_fs(),
        )),
    ));
    let mut registry = tddy_build::PluginRegistry::new();
    registry.register(Arc::new(tddy_build_qemu::QemuPlugin));
    let result = build_vm_image(engine, Arc::new(registry), repo_root, "qemu-minimal:qcow2").await;

    // Then — a valid qcow2 image is produced
    assert!(
        result.is_ok(),
        "build_vm_image must succeed: {:?}",
        result.err()
    );
    let image_path: PathBuf = result.unwrap();
    assert!(
        image_path.exists(),
        "qcow2 output must exist at {}",
        image_path.display()
    );
    let magic = std::fs::read(&image_path).expect("produced image must be readable");
    assert_eq!(
        &magic[..4],
        b"QFI\xfb",
        "produced image must be qcow2 format"
    );
}
