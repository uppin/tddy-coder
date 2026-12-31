//! Assemble [`SandboxPlan`] from explicit command + recipe — no action-type awareness.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use tddy_sandbox_contract::builder::{
    MachPolicy, MountSpec, NetworkSpec, PolicySpec, SandboxBuilder, SandboxPlan,
};
use tddy_sandbox_contract::error::SandboxError;
use tddy_sandbox_contract::network::EgressPolicy;
use tddy_sandbox_contract::ports::ExecReadProbe;
use tddy_sandbox_contract::SecretSpec;
use tddy_sandbox_rules::{system_baseline_reads, ReadSpec};

use crate::route_files::materialise_route_files;

/// What a jail is given of the provider route its agent runs on.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct JailRoute {
    /// Non-secret environment; it wins a clash with the jail's own.
    pub env: Vec<(String, String)>,
    /// Delivered out of band, never in the environment map or on argv.
    pub secrets: Vec<SecretSpec>,
    /// Written owner-only into the scratch.
    pub files: Vec<JailRouteFile>,
}

/// A file a route needs beside the jail's process.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JailRouteFile {
    /// One plain file name within the route directory.
    pub name: String,
    pub contents: String,
}

/// Named sandbox recipe overlay applied on top of generic exec/read detection.
///
/// The recipes are generic shapes of process. What a particular tool needs — its home, files,
/// secrets, policy, network — is declared in its tool file and lowered by
/// [`crate::tool_grants`], so no recipe names a tool (`#agent-tools 10/12`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SandboxRecipe {
    /// OS baseline + runner/primary binary reads only.
    Generic,
    /// Interactive shell — fork + PTY, no JIT.
    Shell,
    /// `tddy-sandbox-runner` hosting a generic `--pty-command` action.
    RunnerPty,
}

fn parse_recipe_name(name: &str) -> SandboxRecipe {
    match name {
        "bash" | "shell" => SandboxRecipe::Shell,
        _ => SandboxRecipe::Generic,
    }
}

/// Request to build a plan that runs `tddy-sandbox-runner` (or similar) inside the jail.
pub struct RunnerPlanRequest {
    pub project_root: PathBuf,
    pub scratch_dir: PathBuf,
    pub egress_dir: PathBuf,
    pub profile_path: PathBuf,
    pub runner_argv: Vec<String>,
    pub env: BTreeMap<String, String>,
    pub loopback_allow_ports: Vec<u16>,
    pub ipc_socket: Option<PathBuf>,
    pub mounts: Vec<MountSpec>,
    pub recipe: Option<SandboxRecipe>,
    // TODO(jail-agnostic): read by no recipe since the agent recipes went
    // (docs/dev/todo/2026-11-03-plan-requests-host-home-is-unread.md).
    pub host_home: Option<PathBuf>,
    /// The session's provider route, when it runs on one: its secrets become jail secrets
    /// (`TDDY_SECRET_<NAME>`), and no host OAuth token is injected beside them.
    pub route: Option<JailRoute>,
    /// The directory the jail keeps read-only to the process ([`SandboxPlan::context_dir`]).
    pub context_dir: Option<PathBuf>,
    /// The process speaks RPC over its stdio ([`SandboxPlan::stdio`]).
    pub stdio: bool,
}

/// Request to build a plan that runs an arbitrary command directly inside the jail.
pub struct ProcessPlanRequest {
    pub project_root: PathBuf,
    pub scratch_dir: PathBuf,
    pub egress_dir: PathBuf,
    pub profile_path: PathBuf,
    pub command: Vec<String>,
    pub env: BTreeMap<String, String>,
    pub mounts: Vec<MountSpec>,
    pub recipe: SandboxRecipe,
    pub host_home: Option<PathBuf>,
    pub cwd: Option<PathBuf>,
    pub extra_reads: Vec<ReadSpec>,
    pub stdin: Option<Vec<u8>>,
}

fn primary_binary_from_command(command: &[String]) -> Option<PathBuf> {
    command.first().map(PathBuf::from)
}

/// `path` in canonical form when it names a file by path; a bare program name has none.
fn canonical_binary_path(fs: &dyn tddy_fs_contract::Fs, path: &str) -> Option<PathBuf> {
    if path.contains('/') {
        fs.canonicalize(std::path::Path::new(path)).ok()
    } else {
        None
    }
}

fn collect_reads(
    fs: &dyn tddy_fs_contract::Fs,
    probe: &dyn ExecReadProbe,
    recipe: SandboxRecipe,
    runner_binary: Option<&Path>,
) -> Vec<ReadSpec> {
    let mut reads = Vec::new();
    match recipe {
        SandboxRecipe::Generic | SandboxRecipe::Shell | SandboxRecipe::RunnerPty => {
            reads.extend(system_baseline_reads());
            if let Some(primary) = runner_binary {
                let canon = canonical_binary_path(fs, &primary.to_string_lossy())
                    .unwrap_or_else(|| primary.to_path_buf());
                reads.extend(probe.binary_exec_reads(&canon));
            }
        }
    }
    if let Some(runner) = runner_binary {
        let canon = canonical_binary_path(fs, &runner.to_string_lossy())
            .unwrap_or_else(|| runner.to_path_buf());
        reads.extend(probe.binary_exec_reads(&canon));
    }
    reads
}

fn generic_exec_policy() -> PolicySpec {
    PolicySpec {
        allow_dynamic_code_generation: true,
        allow_process_fork: true,
        mach_lookup: MachPolicy::All,
        sysctl_read: true,
        pseudo_tty: false,
        exec_paths: vec![],
    }
}

/// The policy of a jail whose runner hosts a PTY process: JIT, fork, every Mach service, a
/// pseudo-terminal, and the system directories a shell execs from.
pub fn runner_pty_policy() -> PolicySpec {
    PolicySpec {
        allow_dynamic_code_generation: true,
        allow_process_fork: true,
        mach_lookup: MachPolicy::All,
        sysctl_read: true,
        pseudo_tty: true,
        exec_paths: shell_interactive_policy().exec_paths,
    }
}

fn policy_for_recipe(recipe: SandboxRecipe) -> PolicySpec {
    match recipe {
        SandboxRecipe::Shell => shell_interactive_policy(),
        SandboxRecipe::RunnerPty => runner_pty_policy(),
        SandboxRecipe::Generic => generic_exec_policy(),
    }
}

pub fn shell_interactive_policy() -> PolicySpec {
    PolicySpec {
        allow_dynamic_code_generation: false,
        allow_process_fork: true,
        mach_lookup: MachPolicy::Names(vec![]),
        sysctl_read: false,
        pseudo_tty: true,
        exec_paths: [
            "/usr/bin",
            "/bin",
            "/sbin",
            "/usr/libexec",
            "/System",
            "/Library",
        ]
        .into_iter()
        .map(PathBuf::from)
        .collect(),
    }
}

fn finish_builder(
    builder: SandboxBuilder,
    recipe: SandboxRecipe,
) -> Result<SandboxPlan, SandboxError> {
    builder.policy(policy_for_recipe(recipe)).build()
}

/// Add `route`'s secrets to `builder` as jail secrets — delivered to the agent child by the runner
/// from owner-only files, never in the jail's environment map or on argv.
pub fn route_secrets(builder: SandboxBuilder, route: &JailRoute) -> SandboxBuilder {
    route.secrets.iter().fold(builder, |builder, secret| {
        builder.secret(secret.env_name.as_str(), secret.source.clone())
    })
}

/// Build a [`SandboxPlan`] for `tddy-sandbox-runner` inside the jail.
///
/// The recipe is what the caller names (a generic shape; [`SandboxRecipe::Generic`] when none): the
/// runner's argv is never read for what it runs. A jail lowered from a tool definition overrides the
/// plan's policy, reads, network and secrets with the tool's own
/// (`tddy_daemon_sandbox::tool_jail::build_tool_jail_plan`).
pub fn build_runner_plan(
    fs: &dyn tddy_fs_contract::Fs,
    probe: &dyn ExecReadProbe,
    params: RunnerPlanRequest,
) -> Result<SandboxPlan, SandboxError> {
    let recipe = params.recipe.unwrap_or(SandboxRecipe::Generic);
    let runner = params.runner_argv.first().map(Path::new);
    let reads = collect_reads(fs, probe, recipe, runner);

    // A routed session's non-secret environment joins the jail's, and the route's value wins a
    // clash. Its files are written owner-only into the scratch; the variable that names the first
    // of them is the launch's (`coding_agent.route.config_env`), set where the process is rendered.
    let mut env = params.env;
    if let Some(route) = &params.route {
        env.extend(route.env.iter().cloned());
        materialise_route_files(fs, &params.scratch_dir, route)?;
    }

    let mut builder = SandboxBuilder::new(
        params.project_root,
        params.scratch_dir,
        params.egress_dir,
        params.runner_argv,
    )
    .profile_path(params.profile_path)
    .ipc_socket(params.ipc_socket)
    .context_dir(params.context_dir)
    .stdio(params.stdio)
    .reads(reads)
    .mounts(params.mounts)
    .network(NetworkSpec {
        loopback_allow_ports: params.loopback_allow_ports,
        // The OAuth callback is opened by a tool that declares it (`tool_grants::lower_network`).
        allow_oauth_inbound: false,
        // A recipe-built jail keeps today's unrestricted egress until its tool declares hosts. A
        // jail lowered from tools overrides this with `tool_grants::lower_network`'s union.
        egress: EgressPolicy::Any,
    })
    .env_map(env);
    if let Some(route) = &params.route {
        builder = route_secrets(builder, route);
    }

    finish_builder(builder, recipe)
}

/// Build a [`SandboxPlan`] for running a command directly inside the jail (action orchestration).
pub fn build_process_plan(
    fs: &dyn tddy_fs_contract::Fs,
    probe: &dyn ExecReadProbe,
    params: ProcessPlanRequest,
) -> Result<SandboxPlan, SandboxError> {
    let primary = primary_binary_from_command(&params.command);
    let mut reads = collect_reads(fs, probe, params.recipe, primary.as_deref());
    reads.extend(params.extra_reads);

    let builder = SandboxBuilder::new(
        params.project_root,
        params.scratch_dir,
        params.egress_dir,
        params.command,
    )
    .profile_path(params.profile_path)
    .reads(reads)
    .mounts(params.mounts)
    .env_map(params.env)
    .cwd(params.cwd)
    .stdin(params.stdin);

    finish_builder(builder, params.recipe)
}

/// Parse an optional recipe name string (from action params).
pub fn recipe_from_name(name: Option<&str>) -> SandboxRecipe {
    name.map(parse_recipe_name)
        .unwrap_or(SandboxRecipe::Generic)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The probe the test answers with: this plan reads nothing but the OS baseline, so a binary's
    /// own reads are refused rather than silently skipped.
    struct NoBinaryReads;

    impl ExecReadProbe for NoBinaryReads {
        fn process_exec_reads(&self, _binary: &Path) -> Vec<ReadSpec> {
            system_baseline_reads()
        }

        fn binary_exec_reads(&self, _binary: &Path) -> Vec<ReadSpec> {
            Vec::new()
        }
    }

    #[test]
    fn process_plan_carries_cwd_into_spec() {
        let cwd = PathBuf::from("/tmp/tddy-plan-cwd-test/project");
        let plan = build_process_plan(
            &tddy_fs_testing::DiskFs,
            &NoBinaryReads,
            ProcessPlanRequest {
                project_root: PathBuf::from("/tmp/tddy-plan-cwd-test/project"),
                scratch_dir: PathBuf::from("/tmp/tddy-plan-cwd-test/project/.work"),
                egress_dir: PathBuf::from("/tmp/tddy-plan-cwd-test/out"),
                profile_path: PathBuf::from("/tmp/tddy-plan-cwd-test/project/profile.sb"),
                command: vec!["/bin/echo".into(), "hi".into()],
                env: BTreeMap::new(),
                mounts: vec![],
                recipe: SandboxRecipe::Generic,
                host_home: None,
                cwd: Some(cwd.clone()),
                extra_reads: vec![],
                stdin: None,
            },
        )
        .expect("plan must build");
        assert_eq!(plan.spec.cwd.as_ref(), Some(&cwd));
    }
}
