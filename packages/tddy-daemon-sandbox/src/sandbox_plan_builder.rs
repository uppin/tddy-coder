//! Build [`SandboxPlan`] from action orchestration inputs — outside `tddy-sandbox`.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use tddy_actions_api::api::{ActionInput, ActionSpec};
use tddy_sandbox_api::api::builder::{MountSpec, ReadReason, ReadSpec};
use tddy_sandbox_api::api::{SandboxError, SandboxPlan};
use tddy_sandbox_recipes::{
    build_process_plan, build_runner_plan, recipe_from_name, ProcessPlanRequest, RunnerPlanRequest,
    SandboxRecipe,
};
use tddy_sandbox_rules::scratch_runner_env;

use crate::sandbox_session::{pick_free_loopback_port, resolve_sandbox_runner_path};

/// Paths produced when building a runner-based confined action (PTY mode).
pub struct ActionRunnerArtifacts {
    pub plan: SandboxPlan,
    pub ready_marker: PathBuf,
    pub grpc_socket: PathBuf,
    pub egress_dir: PathBuf,
}

/// Layout for a confined action: writable egress + scratch under a project root.
pub struct ActionSandboxLayout {
    pub project_root: PathBuf,
    pub scratch_dir: PathBuf,
    pub egress_dir: PathBuf,
    pub profile_path: PathBuf,
}

impl ActionSandboxLayout {
    pub fn under_output_dir(output_dir: &Path, action_id: &str) -> Self {
        let project_root = output_dir.join("sandbox").join(action_id);
        Self {
            scratch_dir: project_root.join(".work"),
            egress_dir: output_dir.to_path_buf(),
            profile_path: project_root.join("sandbox.sb"),
            project_root,
        }
    }
}

fn input_mounts(inputs: &[ActionInput]) -> Vec<MountSpec> {
    inputs
        .iter()
        .map(|input| MountSpec {
            host: input.host_path.clone(),
            jail: input
                .jail_path
                .clone()
                .or_else(|| Some(input.host_path.clone())),
            writable: input.writable,
        })
        .collect()
}

/// Create the directories an action jail needs.
fn ensure_layout_dirs(
    fs: &dyn tddy_fs_contract::Fs,
    layout: &ActionSandboxLayout,
) -> Result<(PathBuf, PathBuf), SandboxError> {
    create_dir_on(fs, &layout.project_root)?;
    let scratch_home = layout.scratch_dir.join("home");
    let scratch_tmp = layout.scratch_dir.join("tmp");
    create_dir_on(fs, &scratch_home)?;
    create_dir_on(fs, &scratch_tmp)?;
    Ok((scratch_home, scratch_tmp))
}

/// Create `path` and its parents through the filesystem port.
fn create_dir_on(fs: &dyn tddy_fs_contract::Fs, path: &Path) -> Result<(), SandboxError> {
    fs.create_dir_all(path)
        .map_err(|e| SandboxError::Io(e.to_string()))
}

fn canonicalize_path(fs: &dyn tddy_fs_contract::Fs, path: &Path) -> PathBuf {
    fs.canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}

fn is_allowed_cwd(
    fs: &dyn tddy_fs_contract::Fs,
    cwd: &Path,
    layout: &ActionSandboxLayout,
    mounts: &[MountSpec],
) -> bool {
    let cwd = canonicalize_path(fs, cwd);
    let under = |base: &Path| cwd.starts_with(canonicalize_path(fs, base));
    if under(&layout.project_root) || under(&layout.scratch_dir) || under(&layout.egress_dir) {
        return true;
    }
    mounts
        .iter()
        .any(|m| cwd.starts_with(canonicalize_path(fs, &m.host)))
}

fn resolve_action_cwd(
    fs: &dyn tddy_fs_contract::Fs,
    spec: &ActionSpec,
    layout: &ActionSandboxLayout,
    mounts: &[MountSpec],
) -> Result<PathBuf, SandboxError> {
    let cwd = match &spec.working_dir {
        Some(wd) => canonicalize_path(fs, wd),
        None => canonicalize_path(fs, &layout.project_root),
    };
    if !is_allowed_cwd(fs, &cwd, layout, mounts) {
        return Err(SandboxError::InvalidSpec(format!(
            "working_dir {} is outside writable jail tree and mounts",
            cwd.display()
        )));
    }
    Ok(cwd)
}

fn extra_read_specs(fs: &dyn tddy_fs_contract::Fs, paths: &[PathBuf]) -> Vec<ReadSpec> {
    paths
        .iter()
        .map(|p| ReadSpec::subpath(canonicalize_path(fs, p), ReadReason::BinaryDeps))
        .collect()
}

/// Assemble a generic process [`SandboxPlan`] from an [`ActionSpec`] (orchestrator-only).
pub fn build_action_sandbox_plan(
    fs: &dyn tddy_fs_contract::Fs,
    ports: &tddy_sandbox_api::api::SandboxPorts,
    spec: &ActionSpec,
    layout: &ActionSandboxLayout,
    session_id: &str,
    extra_env: BTreeMap<String, String>,
) -> Result<SandboxPlan, SandboxError> {
    let sandbox = spec
        .sandbox
        .as_ref()
        .ok_or_else(|| SandboxError::InvalidSpec("missing sandbox request".into()))?;

    let recipe = recipe_from_name(sandbox.recipe.as_deref().or(Some(spec.kind.as_str())));

    let (scratch_home, scratch_tmp) = ensure_layout_dirs(fs, layout)?;
    let ipc_stub = layout.project_root.join("tool_ipc.sock");
    let mounts = input_mounts(&spec.inputs);
    let cwd = resolve_action_cwd(fs, spec, layout, &mounts)?;

    let mut env = scratch_runner_env(
        &scratch_home,
        &scratch_tmp,
        session_id,
        &ipc_stub,
        &sandbox.output_dir,
    );
    env.extend(extra_env);

    build_process_plan(
        fs,
        ports.probe.as_ref(),
        ProcessPlanRequest {
            project_root: layout.project_root.clone(),
            scratch_dir: layout.scratch_dir.clone(),
            egress_dir: sandbox.output_dir.clone(),
            profile_path: layout.profile_path.clone(),
            command: spec.command.clone(),
            env,
            mounts,
            recipe,
            host_home: std::env::var_os("HOME").map(PathBuf::from),
            cwd: Some(cwd),
            extra_reads: extra_read_specs(fs, &sandbox.extra_read_paths),
            stdin: sandbox.stdin.as_ref().map(|s| s.as_bytes().to_vec()),
        },
    )
}

/// Assemble a sandbox-runner [`SandboxPlan`] for PTY-mode actions.
pub fn build_action_runner_plan(
    fs: &dyn tddy_fs_contract::Fs,
    ports: &tddy_sandbox_api::api::SandboxPorts,
    spec: &ActionSpec,
    layout: &ActionSandboxLayout,
    session_id: &str,
    extra_env: BTreeMap<String, String>,
) -> Result<ActionRunnerArtifacts, SandboxError> {
    let sandbox = spec
        .sandbox
        .as_ref()
        .ok_or_else(|| SandboxError::InvalidSpec("missing sandbox request".into()))?;

    if spec.command.is_empty() {
        return Err(SandboxError::InvalidSpec(
            "pty sandbox action requires non-empty command".into(),
        ));
    }

    let recipe = SandboxRecipe::RunnerPty;
    let (scratch_home, scratch_tmp) = ensure_layout_dirs(fs, layout)?;
    let ipc_stub = layout.project_root.join("tool_ipc.sock");
    let mounts = input_mounts(&spec.inputs);
    let cwd = resolve_action_cwd(fs, spec, layout, &mounts)?;

    let project_root = canonicalize_path(fs, &layout.project_root);
    let egress_dir = canonicalize_path(fs, &sandbox.output_dir);
    let scratch_dir = project_root.join(".work");
    let context_dir = project_root.join("context");
    create_dir_on(fs, &context_dir)?;

    let ready_marker = project_root.join("sandbox.ready");
    let grpc_socket = project_root.join("sandbox.grpc.sock");
    let tool_ipc_socket = project_root.join("tool_ipc.sock");

    let grpc_port = pick_free_loopback_port().map_err(SandboxError::InvalidSpec)?;
    let shim_port = pick_free_loopback_port().map_err(SandboxError::InvalidSpec)?;

    let mut env = scratch_runner_env(
        &scratch_home,
        &scratch_tmp,
        session_id,
        &ipc_stub,
        &egress_dir,
    );
    env.extend(extra_env);

    let runner = resolve_sandbox_runner_path();
    let mut runner_argv = vec![
        runner,
        "--session-id".into(),
        session_id.to_string(),
        "--context-dir".into(),
        context_dir.to_string_lossy().into_owned(),
        "--cwd".into(),
        cwd.to_string_lossy().into_owned(),
        "--grpc-socket".into(),
        grpc_socket.to_string_lossy().into_owned(),
        "--tool-ipc-socket".into(),
        tool_ipc_socket.to_string_lossy().into_owned(),
        "--ready-marker".into(),
        ready_marker.to_string_lossy().into_owned(),
        "--grpc-listen-port".into(),
        grpc_port.to_string(),
        "--egress-shim-port".into(),
        shim_port.to_string(),
    ];
    for arg in &spec.command {
        runner_argv.push(format!("--pty-command={arg}"));
    }

    #[cfg(target_os = "linux")]
    {
        runner_argv.push("--grpc-uds".into());
        runner_argv.push(grpc_socket.to_string_lossy().into_owned());
    }

    let plan = build_runner_plan(
        fs,
        ports.probe.as_ref(),
        RunnerPlanRequest {
            project_root: project_root.clone(),
            scratch_dir: scratch_dir.clone(),
            egress_dir: egress_dir.clone(),
            profile_path: layout.profile_path.clone(),
            runner_argv,
            env,
            loopback_allow_ports: vec![grpc_port, shim_port],
            ipc_socket: Some(tool_ipc_socket),
            mounts,
            recipe: Some(recipe),
            host_home: std::env::var_os("HOME").map(PathBuf::from),
            // The jail runs an action's command and hosts no agent, so it takes no provider route.
            route: None,
            context_dir: Some(context_dir.clone()),
            stdio: false,
        },
    )?;

    Ok(ActionRunnerArtifacts {
        plan,
        ready_marker,
        grpc_socket,
        egress_dir,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use tddy_actions_api::api::{ChannelMode, SandboxRequest};

    fn minimal_spec(output_dir: &Path) -> ActionSpec {
        ActionSpec {
            id: "test-action".into(),
            kind: "bash".into(),
            command: vec!["/bin/echo".into(), "hi".into()],
            inputs: vec![],
            outputs: vec![],
            env: BTreeMap::new(),
            working_dir: None,
            channel_mode: ChannelMode::Combined,
            sandbox: Some(SandboxRequest {
                output_dir: output_dir.to_path_buf(),
                extra_read_paths: vec![PathBuf::from("/usr/bin")],
                recipe: Some("bash".into()),
                stdin: None,
            }),
            session: None,
            pipeline: None,
        }
    }

    #[test]
    fn build_plan_includes_extra_read_paths() {
        let tmp = tempfile::tempdir().expect("tmpdir");
        let layout = ActionSandboxLayout::under_output_dir(tmp.path(), "test-action");
        let spec = minimal_spec(tmp.path());
        let plan = build_action_sandbox_plan(
            &tddy_fs_testing::DiskFs,
            &tddy_sandbox_testing::a_sandbox_ports(),
            &spec,
            &layout,
            "sess",
            BTreeMap::new(),
        )
        .expect("plan must build");
        assert!(
            plan.reads.iter().any(|r| r.host == Path::new("/usr/bin")),
            "extra_read_paths must appear in plan reads"
        );
    }

    /// A PTY-mode action: its command runs under `tddy-sandbox-runner`, whose argv is the plan's.
    fn a_pty_action_runner_argv(tmp: &Path) -> Vec<String> {
        let layout = ActionSandboxLayout::under_output_dir(tmp, "test-action");
        let spec = minimal_spec(tmp);
        build_action_runner_plan(
            &tddy_fs_testing::DiskFs,
            &tddy_sandbox_testing::a_sandbox_ports(),
            &spec,
            &layout,
            "sess",
            BTreeMap::new(),
        )
        .expect("runner plan must build")
        .plan
        .spec
        .command
    }

    /// The runner reads no model (`#agent-tools 24/28`): a jail that runs an action's command
    /// describes no agent, so its argv names no `--model`.
    #[test]
    fn the_sandbox_plan_argv_carries_no_model_flag() {
        // Given
        let tmp = tempfile::tempdir().expect("tmpdir");

        // When
        let argv = a_pty_action_runner_argv(tmp.path());

        // Then
        assert!(
            argv.iter().any(|arg| arg == "--session-id"),
            "the plan's command must be the runner's argv; argv was: {argv:?}"
        );
        assert!(
            !argv.iter().any(|arg| arg == "--model"),
            "the sandbox runner has no --model flag; argv was: {argv:?}"
        );
    }
}
