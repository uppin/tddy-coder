use std::process::{Command, Stdio};

#[cfg(unix)]
use std::os::unix::process::CommandExt;

use tddy_sandbox::{
    append_line_on, egress_log_path, SandboxError, SandboxHandle, SandboxPlan, SandboxSpec,
    SANDBOX_EXEC_STDERR_LOG, SANDBOX_EXEC_STDOUT_LOG, SANDBOX_SPAWN_MANIFEST,
};

use crate::profile::render_plan;

/// Build the `sandbox-exec` argv for a plan: `sandbox-exec -f <profile> /usr/bin/env -i KEY=VAL …
/// <command>`. Pure (no spawn) so the secret-leak property is unit-testable: the env carries
/// `TDDY_SECRET_<NAME>=<scratch file path>`, never the secret value itself.
pub fn sandbox_exec_argv(plan: &SandboxPlan) -> Vec<String> {
    let mut argv = vec![
        "/usr/bin/sandbox-exec".to_string(),
        "-f".to_string(),
        plan.spec.profile_path.to_string_lossy().into_owned(),
        "/usr/bin/env".to_string(),
        "-i".to_string(),
    ];
    for (k, v) in &plan.env.vars {
        argv.push(format!("{k}={v}"));
    }
    argv.extend(plan.spec.command.iter().cloned());
    argv
}

/// Spawn a sandboxed process from an explicit [`SandboxPlan`]: render the strict SBPL profile,
/// materialize copies/symlinks/secrets, then exec `sandbox-exec`.
pub fn spawn_plan(plan: SandboxPlan) -> Result<SandboxHandle, SandboxError> {
    spawn_plan_on(&tddy_fs::DiskFs, plan)
}

/// [`spawn_plan`] through the filesystem port.
pub fn spawn_plan_on(
    fs: &dyn tddy_fs::Fs,
    plan: SandboxPlan,
) -> Result<SandboxHandle, SandboxError> {
    plan.spec.validate()?;

    fs.create_dir_all(&plan.spec.project_root)
        .map_err(|e| SandboxError::Io(e.to_string()))?;
    fs.create_dir_all(&plan.spec.scratch_dir)
        .map_err(|e| SandboxError::Io(e.to_string()))?;
    fs.create_dir_all(&plan.spec.egress_dir)
        .map_err(|e| SandboxError::Io(e.to_string()))?;

    tddy_sandbox::materialize_copies_on(fs, &plan.copies).map_err(SandboxError::Io)?;
    tddy_sandbox::materialize_symlinks_on(fs, &plan.symlinks).map_err(SandboxError::Io)?;
    tddy_sandbox::materialize_secrets_on(fs, &plan.env.secrets, &plan.spec.scratch_dir)
        .map_err(SandboxError::Io)?;

    let profile_text = render_plan(&plan)?;
    fs.write(&plan.spec.profile_path, profile_text.as_bytes())
        .map_err(|e| SandboxError::Io(format!("write profile: {e}")))?;

    let grpc_socket_path = plan.spec.project_root.join("sandbox.grpc.sock");
    let ready_marker_path = plan.spec.project_root.join("sandbox.ready");
    let _ = fs.remove_file(&grpc_socket_path);
    let _ = fs.remove_file(&ready_marker_path);

    let stderr_log = open_egress_log(fs, &plan.spec.egress_dir, SANDBOX_EXEC_STDERR_LOG)?;

    // `--stdio` dedicates the sandboxed process's stdin/stdout to RPC framing (see
    // `tddy_core::stdio_safety`, `tddy-stdio`) instead of the --grpc-uds/--grpc-listen-port
    // transport — pipe both back to the caller instead of routing stdout to an egress log.
    let stdio_mode = stdio_mode_of(&plan);

    let argv = sandbox_exec_argv(&plan);
    let mut cmd = Command::new(&argv[0]);
    cmd.args(&argv[1..]);

    cmd.current_dir(plan.spec.cwd.as_ref().unwrap_or(&plan.spec.project_root));
    cmd.stdin(if stdio_mode || plan.stdin.is_some() {
        Stdio::piped()
    } else {
        Stdio::null()
    });
    if stdio_mode {
        cmd.stdout(Stdio::piped());
    } else {
        let stdout_log = open_egress_log(fs, &plan.spec.egress_dir, SANDBOX_EXEC_STDOUT_LOG)?;
        cmd.stdout(Stdio::from(stdout_log));
    }
    cmd.stderr(Stdio::from(stderr_log));

    #[cfg(unix)]
    unsafe {
        cmd.pre_exec(|| {
            libc::setpgid(0, 0);
            Ok(())
        });
    }

    log::info!(
        target: "tddy_sandbox_darwin::spawn",
        "spawning sandbox-exec (plan) profile={} egress={} command={:?}",
        plan.spec.profile_path.display(),
        plan.spec.egress_dir.display(),
        plan.spec.command,
    );

    let mut child = cmd
        .spawn()
        .map_err(|e| SandboxError::Io(format!("sandbox-exec spawn failed: {e}")))?;

    if let Some(stdin_bytes) = &plan.stdin {
        if let Some(mut stdin) = child.stdin.take() {
            use std::io::Write;
            stdin
                .write_all(stdin_bytes)
                .map_err(|e| SandboxError::Io(format!("write sandbox stdin: {e}")))?;
        }
    }

    let pid = child.id();
    write_spawn_manifest(fs, &plan.spec, pid, &plan.spec.profile_path)?;
    let _ = append_line_on(
        &tddy_fs::DiskFs,
        &egress_log_path(&plan.spec.egress_dir, SANDBOX_EXEC_STDERR_LOG),
        &format!(
            "sandbox-exec spawned pid={pid} profile={}",
            plan.spec.profile_path.display()
        ),
    );

    Ok(SandboxHandle::new(
        child,
        plan.spec.profile_path.clone(),
        grpc_socket_path,
        ready_marker_path,
    ))
}

/// Whether the confined process speaks RPC over its stdio: [`SandboxPlan::stdio`]
/// (`#agent-tools 10/12`), whatever its argv says.
pub(crate) fn stdio_mode_of(plan: &SandboxPlan) -> bool {
    plan.stdio
}

fn open_egress_log(
    fs: &dyn tddy_fs::Fs,
    egress_dir: &std::path::Path,
    name: &str,
) -> Result<std::os::fd::OwnedFd, SandboxError> {
    fs.create_dir_all(egress_dir)
        .map_err(|e| SandboxError::Io(e.to_string()))?;
    let path = egress_log_path(egress_dir, name);
    // The child's stderr is an fd, not file content: opened with `libc::open` and held as
    // an `OwnedFd`, which `Stdio` takes as it took the `File`.
    use std::os::fd::{FromRawFd as _, OwnedFd};
    let c_path = std::ffi::CString::new(path.as_os_str().as_encoded_bytes()).map_err(|_| {
        SandboxError::Io(format!(
            "open egress log {}: not a C string",
            path.display()
        ))
    })?;
    let fd = unsafe {
        libc::open(
            c_path.as_ptr(),
            libc::O_WRONLY | libc::O_CREAT | libc::O_TRUNC | libc::O_CLOEXEC,
            0o644,
        )
    };
    if fd == -1 {
        return Err(SandboxError::Io(format!(
            "open egress log {}: {}",
            path.display(),
            std::io::Error::last_os_error()
        )));
    }
    Ok(unsafe { OwnedFd::from_raw_fd(fd) })
}

fn write_spawn_manifest(
    fs: &dyn tddy_fs::Fs,
    spec: &SandboxSpec,
    pid: u32,
    profile_path: &std::path::Path,
) -> Result<(), SandboxError> {
    let manifest_path = egress_log_path(&spec.egress_dir, SANDBOX_SPAWN_MANIFEST);
    let payload = serde_json::json!({
        "pid": pid,
        "profile_path": profile_path.to_string_lossy(),
        "project_root": spec.project_root.to_string_lossy(),
        "scratch_dir": spec.scratch_dir.to_string_lossy(),
        "egress_dir": spec.egress_dir.to_string_lossy(),
        "command": spec.command,
        "egress_via": "session_channel",
        "network_policy": "deny",
        "logs": {
            "stderr": SANDBOX_EXEC_STDERR_LOG,
            "stdout": SANDBOX_EXEC_STDOUT_LOG,
            "runner": tddy_sandbox::SANDBOX_RUNNER_LOG,
        },
    });
    let text = serde_json::to_string_pretty(&payload)
        .map_err(|e| SandboxError::Io(format!("serialize spawn manifest: {e}")))?;
    fs.write(&manifest_path, text.as_bytes())
        .map_err(|e| SandboxError::Io(format!("write spawn manifest: {e}")))?;
    Ok(())
}

/// Detect common toolchain paths for the read allow-list.
pub fn detect_allow_read_paths() -> Vec<std::path::PathBuf> {
    let mut paths = Vec::new();
    if let Ok(dev) = std::process::Command::new("xcode-select")
        .arg("-p")
        .output()
    {
        if dev.status.success() {
            let p = String::from_utf8_lossy(&dev.stdout).trim().to_string();
            push_allow_path(&mut paths, p);
        }
    }
    if let Ok(node_out) = std::process::Command::new("which").arg("node").output() {
        if node_out.status.success() {
            let node = String::from_utf8_lossy(&node_out.stdout).trim().to_string();
            if let Some(parent) = std::path::Path::new(&node).parent() {
                push_allow_path(&mut paths, parent.to_string_lossy().to_string());
            }
        }
    }
    if let Ok(brew) = std::process::Command::new("brew").arg("--prefix").output() {
        if brew.status.success() {
            let p = String::from_utf8_lossy(&brew.stdout).trim().to_string();
            push_allow_path(&mut paths, p);
        }
    }
    if let Ok(sh_out) = std::process::Command::new("/bin/sh")
        .arg("-c")
        .arg("command -v sh")
        .output()
    {
        if sh_out.status.success() {
            let sh = String::from_utf8_lossy(&sh_out.stdout).trim().to_string();
            push_allow_path(&mut paths, sh.clone());
            if let Some(parent) = std::path::Path::new(&sh).parent() {
                push_allow_path(&mut paths, parent.to_string_lossy().to_string());
            }
        }
    }
    paths
}

fn push_allow_path(paths: &mut Vec<std::path::PathBuf>, raw: String) {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed == "/" {
        return;
    }
    paths.push(std::path::PathBuf::from(trimmed));
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use tddy_sandbox::{
        EnvSpec, NetworkSpec, PolicySpec, ResourceLimits, SandboxPlan, SandboxSpec,
    };

    use super::stdio_mode_of;

    fn a_plan_running(command: Vec<String>, stdio: bool) -> SandboxPlan {
        SandboxPlan {
            spec: SandboxSpec {
                project_root: PathBuf::from("/tmp/tddy-stdio-mode-test"),
                scratch_dir: PathBuf::from("/tmp/tddy-stdio-mode-test/.work"),
                egress_dir: PathBuf::from("/tmp/tddy-stdio-mode-test/out"),
                allow_read_paths: vec![],
                command,
                env: Default::default(),
                profile_path: PathBuf::from("/tmp/tddy-stdio-mode-test/profile.sb"),
                loopback_allow_ports: vec![],
                ipc_socket: None,
                cwd: None,
            },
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
            stdio,
        }
    }

    #[test]
    fn a_plan_marked_stdio_is_spawned_in_stdio_mode_without_the_flag_in_its_argv() {
        // Given — a plan that says stdio, running a command that never spells `--stdio`
        let plan = a_plan_running(vec!["/bin/cat".into()], true);

        // When
        let stdio_mode = stdio_mode_of(&plan);

        // Then
        assert!(stdio_mode, "the plan's `stdio` decides, not the argv");
    }

    #[test]
    fn a_plan_not_marked_stdio_is_not_spawned_in_stdio_mode_whatever_its_argv_says() {
        // Given — `--stdio` in the argv, but the plan does not ask for it
        let plan = a_plan_running(vec!["/bin/cat".into(), "--stdio".into()], false);

        // When
        let stdio_mode = stdio_mode_of(&plan);

        // Then
        assert!(
            !stdio_mode,
            "an argv token must no longer switch the transport"
        );
    }
}
