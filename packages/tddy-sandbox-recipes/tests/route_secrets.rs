//! A routed jail plan carries the account key as a secret reference, never in the jail's
//! environment.
//!
//! Feature: docs/ft/daemon/1-WIP/PRD-2026-10-18-provider-route-sandboxed-routes.md

use std::collections::BTreeMap;
use std::path::Path;

use tddy_sandbox_contract::builder::SandboxPlan;
use tddy_sandbox_contract::ports::ExecReadProbe;
use tddy_sandbox_contract::{SecretSource, SecretSpec};
use tddy_sandbox_recipes::{build_runner_plan, JailRoute, RunnerPlanRequest};
use tddy_sandbox_rules::{ReadReason, ReadSpec};

fn a_meta_route() -> JailRoute {
    JailRoute {
        env: vec![(
            "ANTHROPIC_BASE_URL".to_string(),
            "https://api.meta.ai".to_string(),
        )],
        secrets: vec![SecretSpec {
            env_name: "ANTHROPIC_AUTH_TOKEN".to_string(),
            source: SecretSource::Value("a-meta-key".to_string()),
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

fn a_routed_plan(route: Option<JailRoute>) -> SandboxPlan {
    let dir = tempfile::tempdir().expect("dir");
    build_runner_plan(
        &tddy_fs_testing::DiskFs,
        &TheLinuxProbe,
        RunnerPlanRequest {
            project_root: dir.path().join("repo"),
            scratch_dir: dir.path().join("scratch"),
            egress_dir: dir.path().join("egress"),
            profile_path: dir.path().join("profile.sb"),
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
    .expect("a plan")
}

#[test]
fn a_routed_jail_plan_carries_the_key_as_a_secret_ref_not_in_env() {
    // When
    let plan = a_routed_plan(Some(a_meta_route()));

    // Then
    let env = &plan.spec.env;
    assert!(
        env.contains_key("TDDY_SECRET_ANTHROPIC_AUTH_TOKEN"),
        "{env:?}"
    );
    assert!(
        env.values().all(|v| v != "a-meta-key"),
        "the key is never a jail env value"
    );
    assert_eq!(
        env.get("ANTHROPIC_BASE_URL").map(String::as_str),
        Some("https://api.meta.ai")
    );
}
