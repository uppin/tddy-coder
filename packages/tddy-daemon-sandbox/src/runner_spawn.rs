//! Spawning `tddy-sandbox-runner` in its jail: the spawn parameters and the plan built from them.
//! Moved out of `sandbox_session.rs` unchanged (`#tab-hardening` 3/4, file length gate); its items
//! are re-exported there, so every path is as before.

use std::path::PathBuf;

use tddy_sandbox_api::api::{MountSpec, SandboxError, SandboxPlan};

#[cfg(target_os = "macos")]
use crate::runner_paths::build_allow_read_paths;

/// Parameters for spawning `tddy-sandbox-runner` inside Seatbelt.
pub struct SandboxRunnerSpawn {
    pub project_root: PathBuf,
    pub scratch_dir: PathBuf,
    pub egress_dir: PathBuf,
    pub profile_path: PathBuf,
    pub runner_argv: Vec<String>,
    pub env: std::collections::BTreeMap<String, String>,
    pub loopback_allow_ports: Vec<u16>,
    pub ipc_socket: Option<PathBuf>,
    /// Host directories made available inside the jail (e.g. the project repo, or the persistent
    /// claude home). Empty for the daemon's remote-codebase sessions.
    pub mounts: Vec<MountSpec>,
    /// Host `$HOME` used by the recipe to auto-copy `.claude/.credentials.json` into the jail each
    /// session. `None` disables that per-session copy — required when a **persistent** claude home
    /// is mounted and seeded separately (a re-copy would clobber the jail's refreshed OAuth token).
    pub host_home: Option<PathBuf>,
    /// cgroup v2 delegation parameters from daemon config (Linux cgroups backend only; the macOS and
    /// QEMU backends ignore it). Defaults to an empty [`tddy_sandbox_api::api::CgroupConfig`], letting the
    /// backend derive the delegated base at runtime.
    pub cgroup: tddy_sandbox_api::api::CgroupConfig,
    /// The provider route the jailed agent runs on, when the session runs on a provider account.
    /// Its environment and secrets reach the agent child through [`build_sandbox_plan`]. `None` for
    /// the harness's own vendor, and for a jail that hosts no agent.
    pub route: Option<tddy_agent_backend_api::api::provider_route::HarnessRoute>,
    /// The directory the jail keeps read-only to the runner ([`SandboxPlan::context_dir`]).
    pub context_dir: Option<PathBuf>,
    /// The runner speaks RPC over its stdio ([`SandboxPlan::stdio`]).
    pub stdio: bool,
}

/// Assemble the explicit [`SandboxPlan`] for a runner spawn via `tddy-sandbox-recipes`.
#[cfg(any(target_os = "macos", target_os = "linux"))]
pub fn build_sandbox_plan(
    fs: &dyn tddy_fs_contract::Fs,
    ports: &tddy_sandbox_api::api::SandboxPorts,
    params: SandboxRunnerSpawn,
) -> Result<SandboxPlan, SandboxError> {
    use tddy_sandbox_recipes::{build_runner_plan, RunnerPlanRequest};

    let mut plan = build_runner_plan(
        fs,
        ports.probe.as_ref(),
        RunnerPlanRequest {
            project_root: params.project_root,
            scratch_dir: params.scratch_dir,
            egress_dir: params.egress_dir,
            profile_path: params.profile_path,
            runner_argv: params.runner_argv.clone(),
            env: params.env,
            loopback_allow_ports: params.loopback_allow_ports,
            ipc_socket: params.ipc_socket,
            mounts: params.mounts,
            recipe: None,
            host_home: params.host_home,
            route: params.route.map(jail_route),
            context_dir: params.context_dir,
            stdio: params.stdio,
        },
    )?;
    plan.cgroup = params.cgroup;
    #[cfg(target_os = "macos")]
    let plan = {
        let mut plan = plan;
        merge_allow_read_paths_into_plan(fs, &mut plan, &params.runner_argv);
        plan
    };
    Ok(plan)
}

/// What a jail is given of the harness route its agent runs on.
#[cfg(any(target_os = "macos", target_os = "linux"))]
fn jail_route(
    route: tddy_agent_backend_api::api::provider_route::HarnessRoute,
) -> tddy_sandbox_recipes::JailRoute {
    use tddy_sandbox_api::api::{SecretSource, SecretSpec};
    tddy_sandbox_recipes::JailRoute {
        env: route.env,
        secrets: route
            .secret_env
            .into_iter()
            .map(|(env_name, secret)| SecretSpec {
                env_name,
                source: SecretSource::Value(secret.expose().to_string()),
            })
            .collect(),
        files: route
            .files
            .into_iter()
            .map(|file| tddy_sandbox_recipes::JailRouteFile {
                name: file.name,
                contents: file.contents,
            })
            .collect(),
    }
}

#[cfg(target_os = "macos")]
fn merge_allow_read_paths_into_plan(
    fs: &dyn tddy_fs_contract::Fs,
    plan: &mut SandboxPlan,
    runner_argv: &[String],
) {
    use tddy_sandbox_api::api::builder::{ReadReason, ReadSpec};
    for path in build_allow_read_paths(fs, runner_argv) {
        let spec = ReadSpec::subpath(&path, ReadReason::BinaryDeps).executable();
        if !plan
            .reads
            .iter()
            .any(|r| r.host == spec.host && r.kind == spec.kind)
        {
            plan.reads.push(spec);
        }
    }
}

/// Spawn an already-assembled [`SandboxPlan`] on the backend the binary installed
/// ([`crate::install_sandbox_backend`]).
///
/// The seam for a caller that builds its own plan rather than a runner spawn's
/// ([`crate::workspace_tool_sandbox::build_workspace_tool_plan`] does, because a workspace tool
/// jail holds a different recipe and a different mount set).
pub fn spawn_sandbox_plan(
    fs: std::sync::Arc<dyn tddy_fs_contract::Fs>,
    plan: SandboxPlan,
    ports: &tddy_sandbox_api::api::SandboxPorts,
) -> Result<tddy_sandbox_api::api::SandboxHandle, SandboxError> {
    crate::sandbox_backend()?.spawn_plan(fs, plan, ports.materializer.as_ref())
}

/// Spawn sandbox-runner inside the platform jail (Seatbelt on macOS, cgroups + namespaces on
/// Linux, or the QEMU VM backend when requested).
#[cfg(any(target_os = "macos", target_os = "linux"))]
pub fn spawn_sandbox_runner(
    fs: std::sync::Arc<dyn tddy_fs_contract::Fs>,
    params: SandboxRunnerSpawn,
    ports: &tddy_sandbox_api::api::SandboxPorts,
) -> Result<tddy_sandbox_api::api::SandboxHandle, SandboxError> {
    let plan = build_sandbox_plan(&*fs, ports, params)?;
    spawn_sandbox_plan(fs, plan, ports)
}

#[cfg(not(any(target_os = "macos", target_os = "linux")))]
pub fn spawn_sandbox_runner(
    _fs: std::sync::Arc<dyn tddy_fs_contract::Fs>,
    _params: SandboxRunnerSpawn,
) -> Result<tddy_sandbox_api::api::SandboxHandle, SandboxError> {
    Err(SandboxError::Unsupported {
        platform: std::env::consts::OS.to_string(),
        message: "platform sandboxes are not available on this OS".to_string(),
    })
}

#[cfg(all(test, any(target_os = "macos", target_os = "linux")))]
mod tests {
    use super::*;
    use std::path::Path;
    use tddy_agent_backend_api::api::provider_route::{HarnessRoute, RouteFile, RouteSecret};
    use tddy_sandbox_api::api::{SecretSource, SecretSpec};

    fn a_routed_spawn(dir: &Path) -> SandboxRunnerSpawn {
        SandboxRunnerSpawn {
            project_root: dir.join("repo"),
            scratch_dir: dir.join("scratch"),
            egress_dir: dir.join("egress"),
            profile_path: dir.join("profile.sb"),
            runner_argv: vec!["/opt/tddy-sandbox-runner".to_string()],
            env: std::collections::BTreeMap::new(),
            loopback_allow_ports: Vec::new(),
            ipc_socket: None,
            mounts: Vec::new(),
            host_home: None,
            cgroup: Default::default(),
            route: Some(HarnessRoute {
                env: vec![("BASE_URL".to_string(), "https://api.meta.ai".to_string())],
                secret_env: vec![("AUTH_TOKEN".to_string(), RouteSecret::new("a-key"))],
                files: vec![RouteFile {
                    name: "opencode.json".to_string(),
                    contents: "{}".to_string(),
                }],
                ..HarnessRoute::default()
            }),
            context_dir: None,
            stdio: false,
        }
    }

    #[test]
    fn a_routed_spawns_plan_carries_the_routes_environment_secret_and_file() {
        // Given
        let dir = tempfile::tempdir().expect("dir");

        // When
        let plan = build_sandbox_plan(
            &tddy_fs_testing::DiskFs,
            &tddy_sandbox_testing::a_sandbox_ports(),
            a_routed_spawn(dir.path()),
        )
        .expect("a plan");

        // Then
        assert_eq!(
            plan.spec.env.get("BASE_URL").map(String::as_str),
            Some("https://api.meta.ai")
        );
        assert!(plan.spec.env.values().all(|value| value != "a-key"));
        assert_eq!(
            plan.env.secrets,
            vec![SecretSpec {
                env_name: "AUTH_TOKEN".to_string(),
                source: SecretSource::Value("a-key".to_string()),
            }]
        );
        assert_eq!(
            tddy_fs_testing::Fs::read_to_string(
                &tddy_fs_testing::DiskFs,
                &dir.path().join("scratch/provider-route/opencode.json"),
            )
            .expect("the route file is written"),
            "{}"
        );
    }
}
