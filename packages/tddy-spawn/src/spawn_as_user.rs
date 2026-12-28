//! Running a program as another OS user, returned to the spawn subsystem that owns it.
//!
//! `#unbundle` node 1 lifted these entry points out of `spawner.rs` — whose 2,539 remaining lines
//! are session-spawn machinery: supervisor brokering, LiveKit credentials, log config, startup
//! watches — because `host_tooling`, `ssh_agent`, `host_private_key` and `remote_git_service` call
//! exactly them: three entry points ([`find_program_on_spawn_child_path`], [`run_capture_as_user`],
//! [`start_output_as_user`]) and the transitive closure that makes them work. `#flat-ports` p10
//! first moved their pure half — the `PATH` a child runs with, the program lookup on it, the
//! tool-path anchoring, the token variables and the whole account/privilege layer — into the
//! `tddy-daemon-kernel-privilege` library, then moved this module itself back here, so the spawn
//! machinery lives in the spawn crate and `spawner.rs` re-exports every name again from a
//! crate-local module.
//!
//! `spawner.rs` re-exports every name, so no caller changed and there stays exactly one
//! definition of "drop privileges and exec".
//!
//! Everything that actually drops privileges is `#[cfg(unix)]`: `setgroups`/`setgid`/`setuid` have
//! no meaning elsewhere, and a non-unix build must fail to find the function rather than silently
//! get one that did not drop anything.

pub use tddy_daemon_kernel_privilege::{
    find_program_on_spawn_child_path, merge_spawn_child_path,
    resolve_relative_to_daemon_toolchain_root, resolve_tool_path, CODER_TOKEN_VARIABLES,
    GITHUB_TOKEN_VARIABLES,
};

use std::path::{Path, PathBuf};

#[cfg(unix)]
use crate::pre_exec_stages::StagedCommand;
use std::process::Stdio;
#[cfg(unix)]
use tddy_daemon_kernel_privilege::{plan_privilege_change, resolve_target_account};

/// What [`run_output_as_user`] made of an attempt to run a program as another user.
///
/// The three outcomes stay separate because callers act on them differently: a program that never
/// started is not installed, one that exited non-zero ran and disagreed, and a setup failure says
/// nothing about the program at all.
#[cfg(unix)]
pub struct CaptureAsUser {
    /// The path actually executed, after [`resolve_tool_path`] — what an error message should name.
    pub resolved_program: PathBuf,
    /// `Err` when the program could not be started (not on `PATH`, not executable, or the
    /// privilege drop failed), which is *not* the same as a program that ran and exited non-zero.
    pub result: std::io::Result<std::process::Output>,
}

/// A command built to run as another OS user, and not yet started.
///
/// Kept together because the two travel together: an error message names the program that was
/// actually resolved, which is not the one the caller passed whenever [`resolve_tool_path`] anchored
/// a relative path.
#[cfg(unix)]
struct AsUserCommand {
    resolved_program: PathBuf,
    staged: StagedCommand,
}

/// Build `program args...` to run as `os_user` — program resolution, the passwd lookup, `HOME`,
/// `PATH`, the working directory and the privilege drop.
///
/// Shared by [`run_output_as_user`] and [`start_output_as_user`] rather than written twice: none of
/// it is optional, and a second copy that drifted would produce a child running as the wrong user
/// or reading the wrong `$HOME` — which is precisely the answer these callers exist to get right.
#[cfg(unix)]
fn as_user_command(
    os_user: &str,
    program: &Path,
    args: &[String],
) -> anyhow::Result<AsUserCommand> {
    // Anchor a relative `program` to the daemon's own toolchain root (its own process cwd —
    // nothing in this crate ever calls set_current_dir, so this reliably reflects wherever
    // ./web-dev / cargo run -p tddy-daemon was launched from), not to the target OS user's home
    // directory this function `.current_dir()`s into below before exec-ing. Same rationale as
    // `spawn_as_user`'s `resolve_tool_path` call.
    let daemon_toolchain_root = std::env::current_dir()
        .map_err(|e| anyhow::anyhow!("resolve daemon's own toolchain root (current_dir): {}", e))?;
    let resolved_program = resolve_tool_path(&program.to_string_lossy(), &daemon_toolchain_root);

    let target = resolve_target_account(os_user).map_err(anyhow::Error::msg)?;
    let home_dir = target.home.clone();
    let change = plan_privilege_change(target)?;

    let mut cmd = std::process::Command::new(&resolved_program);
    cmd.args(args)
        // Run from the target user's home: the daemon's own cwd may be unreadable after setuid, and
        // the ACP probe path opens a session against the current directory.
        .current_dir(&home_dir)
        .env("HOME", &home_dir)
        .env("PATH", merge_spawn_child_path(None))
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    // The environment is never a credential: a daemon that has one of these exported must not hand
    // it to a child run as a user, or `gh` would act as whoever exported it.
    for token_variable in GITHUB_TOKEN_VARIABLES {
        cmd.env_remove(token_variable);
    }
    for token_variable in CODER_TOKEN_VARIABLES {
        cmd.env_remove(token_variable);
    }

    let label = format!("{} as {os_user}", resolved_program.display());
    Ok(AsUserCommand {
        resolved_program,
        staged: StagedCommand::new(cmd, &label, change),
    })
}

/// Run `program args...` as the target OS user and hand back its whole result — exit status,
/// stdout and stderr.
///
/// [`run_capture_as_user`] is this with the non-success cases collapsed into an error. A caller
/// that has to *classify* an exit code, or read a tool that reports on stderr (`gh auth status`
/// does), needs the parts kept apart, and the user resolution / `HOME` / privilege drop is the same
/// either way.
///
/// The wait here is unconditional: `Command::output` returns when the child does, and a caller that
/// cannot afford to wait that long wants [`start_output_as_user`] instead.
#[cfg(unix)]
pub fn run_output_as_user(
    os_user: &str,
    program: &Path,
    args: &[String],
) -> anyhow::Result<CaptureAsUser> {
    let AsUserCommand {
        resolved_program,
        staged,
    } = as_user_command(os_user, program, args)?;
    let result = staged
        .spawn()
        .and_then(|started| started.child.wait_with_output());
    Ok(CaptureAsUser {
        resolved_program,
        result,
    })
}

/// A child started by [`start_output_as_user`] and still running, with its pipes already detached.
#[cfg(unix)]
pub struct SpawnedAsUser {
    /// The path actually executed, after [`resolve_tool_path`] — what an error message should name.
    pub resolved_program: PathBuf,
    /// The live child, for the caller to own. Owning it is the whole point: it is the only handle
    /// that can end a command which overruns a deadline, and the only one that can `wait()` it
    /// afterwards so the spawn layer does not keep it as a zombie.
    pub child: std::process::Child,
    /// Detached here instead of being left on `child`, so a caller can hand the pipes to a reader
    /// thread while keeping the kill handle for itself. The two are not separable afterwards.
    pub stdout: std::process::ChildStdout,
    /// The child's stderr — kept apart from stdout because callers classify the two differently.
    pub stderr: std::process::ChildStderr,
}

/// Start `program args...` as the target OS user and hand back the **running** child.
///
/// [`run_output_as_user`] is this plus a wait that nothing can interrupt: it hands back no handle,
/// so a caller that gives up on a slow child cannot end it. The process, the thread waiting on it
/// and its two pipe descriptors then outlive the caller's deadline — which for a daemon that probes
/// every host it lists, on every poll, is a descriptor leak rather than a slow answer.
#[cfg(unix)]
pub fn start_output_as_user(
    os_user: &str,
    program: &Path,
    args: &[String],
) -> anyhow::Result<SpawnedAsUser> {
    let AsUserCommand {
        resolved_program,
        staged,
    } = as_user_command(os_user, program, args)?;
    // The stage watcher ends by itself once the child execs, so the child alone is handed back.
    let mut child = staged.spawn()?.child;
    match (child.stdout.take(), child.stderr.take()) {
        (Some(stdout), Some(stderr)) => Ok(SpawnedAsUser {
            resolved_program,
            child,
            stdout,
            stderr,
        }),
        // `as_user_command` pipes both streams and nothing else has taken them, so this cannot
        // happen — but a child we refuse to hand back is still a child we started, and returning
        // an error while dropping it would leak exactly what this function exists to prevent.
        _ => {
            let _ = child.kill();
            let _ = child.wait();
            anyhow::bail!(
                "{} started without the pipes it was configured with",
                resolved_program.display()
            )
        }
    }
}

/// Run `program args...` as the target OS user and capture stdout. Errors (including non-zero
/// exit) carry stderr so a failing probe surfaces the underlying cause rather than an empty result.
#[cfg(unix)]
pub fn run_capture_as_user(
    os_user: &str,
    program: &Path,
    args: &[String],
) -> anyhow::Result<String> {
    let run = run_output_as_user(os_user, program, args)?;
    let output = run
        .result
        .map_err(|e| anyhow::anyhow!("{}: {}", run.resolved_program.display(), e))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        anyhow::bail!(
            "{} exited with {}: {}",
            run.resolved_program.display(),
            output.status,
            stderr.trim()
        );
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}
