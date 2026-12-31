//! A routed jail's route files are written owner-only into its scratch, and no key shows in the
//! plan's debug output. The variable that names the first file is the launch's
//! (`coding_agent.route.config_env`), so no recipe sets it.
//!
//! Feature: docs/ft/daemon/1-WIP/PRD-2026-10-18-provider-route-sandboxed-routes.md

use std::collections::BTreeMap;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

use tddy_sandbox_contract::builder::SandboxPlan;
use tddy_sandbox_contract::error::SandboxError;
use tddy_sandbox_contract::ports::ExecReadProbe;
use tddy_sandbox_contract::{SecretSource, SecretSpec};
use tddy_sandbox_recipes::{build_runner_plan, JailRoute, JailRouteFile, RunnerPlanRequest};
use tddy_sandbox_rules::{ReadReason, ReadSpec};

const KEY: &str = "a-meta-key";

fn a_route_with_a_config_file(name: &str) -> JailRoute {
    JailRoute {
        files: vec![JailRouteFile {
            name: name.to_string(),
            contents: r#"{"provider":"meta"}"#.to_string(),
        }],
        secrets: vec![SecretSpec {
            env_name: "META_API_KEY".to_string(),
            source: SecretSource::Value(KEY.to_string()),
        }],
        ..JailRoute::default()
    }
}

/// The exec-read probe the test answers with: the OS baseline plus the enclosing directory of the
/// binary, what a non-macOS host answers.
struct TheLinuxProbe;

impl ExecReadProbe for TheLinuxProbe {
    fn process_exec_reads(&self, binary: &Path) -> Vec<ReadSpec> {
        let mut reads = tddy_sandbox_rules::system_baseline_reads();
        reads.extend(self.binary_exec_reads(binary));
        reads
    }

    fn binary_exec_reads(&self, binary: &Path) -> Vec<ReadSpec> {
        binary
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .map(|parent| vec![ReadSpec::subpath(parent, ReadReason::BinaryDeps).executable()])
            .unwrap_or_default()
    }
}

fn a_routed_plan(scratch: &Path, route: Option<JailRoute>) -> Result<SandboxPlan, SandboxError> {
    build_runner_plan(
        &tddy_fs_testing::DiskFs,
        &TheLinuxProbe,
        RunnerPlanRequest {
            project_root: scratch.join("repo"),
            scratch_dir: scratch.join("scratch"),
            egress_dir: scratch.join("egress"),
            profile_path: scratch.join("profile.sb"),
            runner_argv: vec!["/opt/tddy-sandbox-runner".to_string()],
            env: BTreeMap::new(),
            loopback_allow_ports: Vec::new(),
            ipc_socket: None,
            mounts: Vec::new(),
            recipe: None,
            host_home: None,
            route,
            context_dir: None,
            stdio: false,
        },
    )
}

fn mode_of(path: &Path) -> u32 {
    std::fs::metadata(path)
        .expect("the path exists")
        .permissions()
        .mode()
        & 0o777
}

#[test]
fn a_routed_session_writes_its_files_owner_only() {
    // Given
    let dir = tempfile::tempdir().expect("dir");

    // When
    a_routed_plan(
        dir.path(),
        Some(a_route_with_a_config_file("opencode.json")),
    )
    .expect("a plan");

    // Then
    let route_dir = dir.path().join("scratch/provider-route");
    let config = route_dir.join("opencode.json");
    assert_eq!(
        std::fs::read_to_string(&config).expect("the config is written"),
        r#"{"provider":"meta"}"#
    );
    assert_eq!(mode_of(&route_dir), 0o700);
    assert_eq!(mode_of(&config), 0o600);
}

#[test]
fn a_route_file_named_outside_its_directory_is_refused_before_anything_is_written() {
    // Given
    let dir = tempfile::tempdir().expect("dir");

    // When
    let refusal = a_routed_plan(
        dir.path(),
        Some(a_route_with_a_config_file("../escape.json")),
    )
    .expect_err("a name that leaves the route directory is refused");

    // Then
    assert!(
        matches!(refusal, SandboxError::InvalidSpec(_)),
        "{refusal:?}"
    );
    assert!(!dir.path().join("scratch/provider-route").exists());
    assert!(!dir.path().join("scratch/escape.json").exists());
}

#[test]
fn a_plan_built_again_for_the_same_session_replaces_its_route_files() {
    // Given a session whose plan has already written its route files
    let dir = tempfile::tempdir().expect("dir");
    a_routed_plan(
        dir.path(),
        Some(a_route_with_a_config_file("opencode.json")),
    )
    .expect("a plan");

    // When the session is relaunched and its plan built again
    a_routed_plan(
        dir.path(),
        Some(a_route_with_a_config_file("opencode.json")),
    )
    .expect("a second plan");

    // Then
    let files: Vec<_> = std::fs::read_dir(dir.path().join("scratch/provider-route"))
        .expect("the route files directory")
        .map(|entry| entry.expect("an entry").file_name())
        .collect();
    assert_eq!(files, vec![std::ffi::OsString::from("opencode.json")]);
}

#[test]
fn a_routed_plan_shows_no_key_in_its_debug_output() {
    // Given
    let dir = tempfile::tempdir().expect("dir");

    // When
    let plan = a_routed_plan(
        dir.path(),
        Some(a_route_with_a_config_file("opencode.json")),
    )
    .expect("a plan");

    // Then
    assert!(!format!("{plan:?}").contains(KEY));
}
