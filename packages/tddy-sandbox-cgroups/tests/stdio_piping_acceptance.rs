//! Acceptance: `tddy-sandbox-cgroups::spawn_plan_on` must pipe a jailed process's stdin/stdout when
//! the plan asks for it ([`SandboxPlan::stdio`]), as `tddy-sandbox-darwin` does. Without this,
//! `tddy-daemon`'s stdio-based session control channel only works on macOS.
//!
//! What the argv says decides nothing (`#agent-tools 10/12`); the backend's unit tests pin that half.
//!
//! Requires a host that permits unprivileged user namespaces. Without them it fails or
//! self-skips, the same way as `jail_smoke.rs`.
#![cfg(target_os = "linux")]

use std::io::Write;
use std::path::Path;
use tddy_sandbox_fixtures::host_capability::host_offers;

use tddy_sandbox_api::api::{
    EnvSpec, NetworkSpec, PolicySpec, ResourceLimits, SandboxPlan, SandboxSpec,
};
use tddy_sandbox_cgroups::{spawn_plan_on, unprivileged_userns_available};

/// **spawn_plan_pipes_stdin_and_stdout_when_the_plan_asks_for_stdio**: a plan with `stdio` set
/// gets the jailed process's stdin/stdout piped back to the caller — instead of stdout being
/// redirected to the egress log — so `SandboxHandle::take_stdio()` returns `Some` and bytes
/// written to the piped stdin actually reach the jailed process.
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
fn spawn_plan_pipes_stdin_and_stdout_when_the_plan_asks_for_stdio() {
    if !host_offers(
        "cgroups",
        unprivileged_userns_available(),
        "unprivileged user namespaces are forbidden",
    ) {
        return;
    }

    // Given a plan that asks for the stdio transport
    let tmp = tempfile::tempdir().unwrap();
    let project_root = tmp.path().join("proj");
    std::fs::create_dir_all(&project_root).unwrap();
    let spec = SandboxSpec {
        project_root: project_root.clone(),
        scratch_dir: tmp.path().join("scratch"),
        egress_dir: tmp.path().join("egress"),
        allow_read_paths: vec![],
        command: vec!["/bin/sh".to_string(), "-c".to_string(), "cat".to_string()],
        env: Default::default(),
        profile_path: tmp.path().join("profile.sb"),
        loopback_allow_ports: vec![],
        ipc_socket: None,
        cwd: None,
    };
    let plan = SandboxPlan {
        spec,
        reads: vec![],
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
    };

    // When
    let mut handle = spawn_plan_on(
        std::sync::Arc::new(tddy_fs_testing::DiskFs),
        plan,
        &NothingToMaterialize,
    )
    .expect("spawn a cgroups jail that talks over stdio");

    // Then
    let (mut stdin, mut stdout) = handle
        .take_stdio()
        .expect("stdio must be piped when the plan asks for it");
    stdin
        .write_all(b"stdio-piping-round-trip\n")
        .expect("write to piped stdin");
    drop(stdin);

    use std::io::Read;
    let mut echoed = String::new();
    stdout
        .read_to_string(&mut echoed)
        .expect("read piped stdout");
    assert_eq!(echoed, "stdio-piping-round-trip\n");

    handle.child_mut().wait().ok();
}
