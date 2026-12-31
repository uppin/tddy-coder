//! Acceptance: the jail's bind mounts.
//!
//! A plan can declare a read that lives on a mount with restrictions of its own
//! (`nosuid`, `nodev`, `noexec`). The kernel locks those for a user namespace, so a read-only
//! remount that drops one is refused (`EPERM`) and the whole spawn fails. Ubuntu's
//! `/etc/resolv.conf` is such a read: a link into `/run`, a `nosuid,nodev,noexec` tmpfs.
//!
//! `/proc` is mounted `nosuid,nodev,noexec` on every Linux host, so a link into it has the same
//! shape without needing privileges to make a mount.
//!
//! A mount that cannot be made at all fails the spawn, naming the step and the paths.
//!
//! And the platform's own read grants ([`system_baseline_reads`]), which every session's jail holds,
//! must leave a dynamically linked program able to start: its loader and libraries are among them.
//!
//! Requires a host that permits unprivileged user namespaces; self-skips otherwise, same pattern
//! as `jail_smoke.rs`.
#![cfg(target_os = "linux")]

use std::io::Read;
use std::path::Path;
use tddy_sandbox_fixtures::host_capability::host_offers;

use tddy_sandbox_api::api::{
    system_baseline_reads, EnvSpec, MountSpec, NetworkSpec, PolicySpec, ReadReason, ReadSpec,
    ResourceLimits, SandboxPlan, SandboxSpec,
};
use tddy_sandbox_cgroups::{spawn_plan_on, unprivileged_userns_available};

/// The materialiser the test answers with: this jail's plan materialises nothing, so a real
/// copy, symlink or secret is refused rather than silently skipped.
struct NothingToMaterialize;

impl tddy_sandbox_api::api::PlanMaterializer for NothingToMaterialize {
    fn copies(
        &self,
        _fs: &dyn tddy_fs_contract::Fs,
        copies: &[tddy_sandbox_api::api::CopySpec],
    ) -> Result<(), String> {
        assert!(copies.is_empty(), "this jail's plan materialises no copies");
        Ok(())
    }

    fn symlinks(
        &self,
        _fs: &dyn tddy_fs_contract::Fs,
        symlinks: &[tddy_sandbox_api::api::SymlinkSpec],
    ) -> Result<(), String> {
        assert!(
            symlinks.is_empty(),
            "this jail's plan materialises no symlinks"
        );
        Ok(())
    }

    fn secrets(
        &self,
        _fs: &dyn tddy_fs_contract::Fs,
        secrets: &[tddy_sandbox_api::api::SecretSpec],
        _scratch_dir: &Path,
    ) -> Result<(), String> {
        assert!(
            secrets.is_empty(),
            "this jail's plan materialises no secrets"
        );
        Ok(())
    }
}

#[test]
fn a_read_linked_into_a_restricted_mount_is_readable_and_not_writable_in_the_jail() {
    if !host_offers(
        "cgroups",
        unprivileged_userns_available(),
        "unprivileged user namespaces are forbidden",
    ) {
        return;
    }

    // Given a declared read that is a link into a nosuid,nodev,noexec mount
    let tmp = tempfile::tempdir().unwrap();
    let link = tmp.path().join("linked-into-proc");
    std::os::unix::fs::symlink("/proc/version", &link).unwrap();
    let plan = a_plan_reading(
        tmp.path(),
        &link,
        &format!("cat {path} && ! (echo x > {path})", path = link.display()),
    );

    // When
    let mut handle = spawn_plan_on(
        std::sync::Arc::new(tddy_fs_testing::DiskFs),
        plan,
        &NothingToMaterialize,
    )
    .expect("spawn a jail that reads from a nosuid,nodev,noexec mount");

    // Then
    let (_stdin, mut stdout) = handle.take_stdio().expect("the plan asks for stdio");
    let mut printed = String::new();
    stdout
        .read_to_string(&mut printed)
        .expect("read the jail's output");
    let status = handle.child_mut().wait().expect("await the jailed process");
    assert!(status.success(), "jailed process exited: {status:?}");
    assert_eq!(
        printed,
        std::fs::read_to_string("/proc/version").expect("read /proc/version")
    );
}

#[test]
fn a_mount_that_cannot_be_made_fails_the_spawn_naming_its_paths() {
    if !host_offers(
        "cgroups",
        unprivileged_userns_available(),
        "unprivileged user namespaces are forbidden",
    ) {
        return;
    }

    // Given a plan that binds a file onto a directory, which no kernel does
    let tmp = tempfile::tempdir().unwrap();
    let file = tmp.path().join("a-file");
    std::fs::write(&file, "contents").unwrap();
    let directory = tmp.path().join("a-directory");
    std::fs::create_dir(&directory).unwrap();
    let mut plan = a_plan_reading(tmp.path(), &file, "true");
    plan.reads.clear();
    plan.mounts = vec![MountSpec {
        host: file.clone(),
        jail: Some(directory.clone()),
        writable: false,
    }];

    // When
    let refused = spawn_plan_on(
        std::sync::Arc::new(tddy_fs_testing::DiskFs),
        plan,
        &NothingToMaterialize,
    )
    .err()
    .expect("a file cannot be bound onto a directory");

    // Then
    let message = refused.to_string();
    let step = format!(
        "binding {} onto {}: Not a directory",
        file.display(),
        directory.display()
    );
    assert!(
        message.contains(&step),
        "expected {step:?}, got {message:?}"
    );
}

#[test]
fn a_dynamically_linked_program_runs_in_a_jail_holding_the_platform_read_grants() {
    if !host_offers(
        "cgroups",
        unprivileged_userns_available(),
        "unprivileged user namespaces are forbidden",
    ) {
        return;
    }

    // Given the read grants every session's jail holds, and a shell, which is dynamically linked
    let tmp = tempfile::tempdir().unwrap();
    let mut plan = a_plan_reading(tmp.path(), Path::new("/bin"), "echo ran-in-the-jail");
    plan.reads = system_baseline_reads();

    // When
    let mut handle = spawn_plan_on(
        std::sync::Arc::new(tddy_fs_testing::DiskFs),
        plan,
        &NothingToMaterialize,
    )
    .expect("spawn a jail holding the platform read grants");

    // Then
    let (_stdin, mut stdout) = handle.take_stdio().expect("the plan asks for stdio");
    let mut printed = String::new();
    stdout
        .read_to_string(&mut printed)
        .expect("read the jail's output");
    handle.child_mut().wait().expect("await the jailed process");
    assert_eq!(printed, "ran-in-the-jail\n");
}

#[test]
fn a_writable_mount_inside_a_read_only_grant_is_writable_and_the_grant_itself_is_not() {
    if !host_offers(
        "cgroups",
        unprivileged_userns_available(),
        "unprivileged user namespaces are forbidden",
    ) {
        return;
    }

    // Given a read grant on a directory, and a writable mount of a directory inside it — the shape
    // of a session's worktree beneath a granted ancestor
    let tmp = tempfile::tempdir().unwrap();
    let granted = tmp.path().join("granted");
    let worktree = granted.join("worktree");
    std::fs::create_dir_all(&worktree).unwrap();
    let mut plan = a_plan_reading(
        tmp.path(),
        &granted,
        &format!(
            "echo written > {worktree}/proof && ! (echo refused > {granted}/outside)",
            worktree = worktree.display(),
            granted = granted.display()
        ),
    );
    plan.mounts = vec![MountSpec::read_write(&worktree)];

    // When
    let mut handle = spawn_plan_on(
        std::sync::Arc::new(tddy_fs_testing::DiskFs),
        plan,
        &NothingToMaterialize,
    )
    .expect("spawn the jail");

    // Then
    let status = handle.child_mut().wait().expect("await the jailed process");
    assert!(status.success(), "jailed process exited: {status:?}");
    assert_eq!(
        std::fs::read_to_string(worktree.join("proof")).expect("the jail wrote its proof"),
        "written\n"
    );
    assert!(
        !granted.join("outside").exists(),
        "the jail wrote into a read-only grant"
    );
}

/// A plan running `script` with `read` declared as its only, non-executable, read grant.
fn a_plan_reading(root: &Path, read: &Path, script: &str) -> SandboxPlan {
    let project_root = root.join("proj");
    std::fs::create_dir_all(&project_root).unwrap();
    let spec = SandboxSpec {
        project_root,
        scratch_dir: root.join("scratch"),
        egress_dir: root.join("egress"),
        allow_read_paths: vec![],
        command: vec!["/bin/sh".to_string(), "-c".to_string(), script.to_string()],
        env: [("PATH".to_string(), "/usr/bin:/bin".to_string())].into(),
        profile_path: root.join("profile.sb"),
        loopback_allow_ports: vec![],
        ipc_socket: None,
        cwd: None,
    };
    SandboxPlan {
        spec,
        reads: vec![ReadSpec::literal(read, ReadReason::Custom)],
        mounts: vec![],
        copies: vec![],
        symlinks: vec![],
        env: EnvSpec::default(),
        policy: PolicySpec::default(),
        network: NetworkSpec::default(),
        limits: ResourceLimits::default(),
        stdin: None,
        cgroup: Default::default(),
        context_dir: None,
        stdio: true,
    }
}
