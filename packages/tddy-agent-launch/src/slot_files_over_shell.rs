//! An agent's slot files and its session pointer, written on the target its worktree lives on
//! through the remote-shell port ([`tddy_remote_shell::RemoteShell`]).
//!
//! The port bounds every call and says why one failed, so nothing here names a transport: the same
//! two functions serve an ssh target and any transport added later.

use std::path::PathBuf;

use tddy_core::session_pointer::SessionPointer;
use tddy_core::ssh_exec::shell_single_quote;
use tddy_remote_shell::{ExecRequest, FileMode, RemoteShell, RemoteShellError};
use tddy_rpc::Status;

/// Write each of `files` (a rendered launch's slot files: path on the target, bytes) through
/// `shell`, creating its directory, with the target's own default permissions. Refused
/// `DEADLINE_EXCEEDED` naming the target when it does not answer in time.
pub async fn write_slot_files_through(
    shell: &dyn RemoteShell,
    files: &[(PathBuf, Vec<u8>)],
) -> Result<(), Status> {
    for (path, bytes) in files {
        shell
            .write_file(&path.to_string_lossy(), bytes, FileMode::TargetDefault)
            .await
            .map_err(|error| match error {
                RemoteShellError::TimedOut { .. } => Status::deadline_exceeded(error.to_string()),
                other => Status::internal(other.to_string()),
            })?;
    }
    Ok(())
}

/// Place `pointer` for `session_id` on `shell`'s target as
/// `$HOME/.tddy/sessions/<session_id>/session.json` (owner-only) with its `bin/tddy-tools`
/// wrapper, without touching any worktree or its `info/exclude`. Returns the pointer path and the
/// wrapper's `bin` directory, both as the target names them. The wrapper execs the target's own
/// `tddy-tools` (resolved through its login shell); a target with none gets the pointer but no
/// wrapper — its `send`/`monitor` shim keeps working exactly as before.
pub async fn place_session_pointer_through(
    shell: &dyn RemoteShell,
    pointer: &SessionPointer,
    session_id: &str,
) -> Result<(PathBuf, Option<PathBuf>), Status> {
    if session_id.trim().is_empty() {
        return Err(Status::internal(
            "the session pointer has no session id naming its directory on the target".to_string(),
        ));
    }
    let tooling = resolve_target_session_tooling(shell).await?;
    let home = tooling.home;
    let real_tddy_tools = tooling.real_tddy_tools;
    // The session id travels inside a single-quoted word; the home came from the target itself.
    let session_home = format!("{home}/.tddy/sessions/{session_id}");
    let pointer_path = format!("{session_home}/session.json");
    let bin_dir = format!("{session_home}/bin");
    exec_on_target(
        shell,
        &format!(
            "mkdir -p {} {}",
            shell_single_quote(&session_home),
            shell_single_quote(&bin_dir),
        ),
    )
    .await?;
    let bytes =
        serde_json::to_vec_pretty(pointer).map_err(|error| Status::internal(error.to_string()))?;
    write_on_target(shell, &pointer_path, &bytes, FileMode::OwnerOnly).await?;
    let Some(real) = real_tddy_tools.filter(|real| !real.is_empty()) else {
        log::warn!(
            "the target has no tddy-tools on its login PATH: the session pointer is placed without its wrapper"
        );
        return Ok((PathBuf::from(pointer_path), None));
    };
    let wrapper = tddy_core::session_pointer::render_session_tools_wrapper(&real, &pointer_path);
    let wrapper_path = format!("{bin_dir}/tddy-tools");
    write_on_target(
        shell,
        &wrapper_path,
        wrapper.as_bytes(),
        FileMode::TargetDefault,
    )
    .await?;
    exec_on_target(
        shell,
        &format!("chmod +x {}", shell_single_quote(&wrapper_path)),
    )
    .await?;
    Ok((PathBuf::from(pointer_path), Some(PathBuf::from(bin_dir))))
}

/// The target's session tooling: its `$HOME` (session paths the one-call script cannot expand
/// itself arrive absolute) and the `tddy-tools` its login shell finds (the per-session wrapper's
/// target; `None` when the target has none to wrap).
pub(crate) struct TargetSessionTooling {
    pub(crate) home: String,
    pub(crate) real_tddy_tools: Option<String>,
}

/// Resolve [`TargetSessionTooling`]: one call, before anything is placed.
pub(crate) async fn resolve_target_session_tooling(
    shell: &dyn RemoteShell,
) -> Result<TargetSessionTooling, Status> {
    let output = exec_on_target(
        shell,
        "printf 'HOME=%s\\n' \"$HOME\"; command -v tddy-tools || true",
    )
    .await?;
    let text = String::from_utf8_lossy(&output.stdout).into_owned();
    let mut lines = text.lines();
    let home = lines
        .next()
        .and_then(|line| line.strip_prefix("HOME="))
        .unwrap_or("")
        .trim()
        .to_string();
    if home.is_empty() {
        return Err(Status::internal(
            "the target named no HOME for the session pointer".to_string(),
        ));
    }
    let real = lines.next().unwrap_or("").trim().to_string();
    Ok(TargetSessionTooling {
        home,
        real_tddy_tools: Some(real).filter(|real| !real.is_empty()),
    })
}

/// Run `command` on the target, refusing when it fails or the target does not answer.
async fn exec_on_target(
    shell: &dyn RemoteShell,
    command: &str,
) -> Result<tddy_remote_shell::ExecOutput, Status> {
    shell
        .exec(ExecRequest::new(command.to_string()))
        .await
        .map_err(|error| match error {
            RemoteShellError::TimedOut { .. } => Status::deadline_exceeded(error.to_string()),
            other => Status::internal(other.to_string()),
        })?
        .success_or_exited()
        .map_err(|error| match error {
            RemoteShellError::TimedOut { .. } => Status::deadline_exceeded(error.to_string()),
            other => Status::internal(other.to_string()),
        })
}

/// Write `bytes` to `path` on the target, refusing when the target does not answer.
async fn write_on_target(
    shell: &dyn RemoteShell,
    path: &str,
    bytes: &[u8],
    mode: FileMode,
) -> Result<(), Status> {
    shell
        .write_file(path, bytes, mode)
        .await
        .map_err(|error| match error {
            RemoteShellError::TimedOut { .. } => Status::deadline_exceeded(error.to_string()),
            other => Status::internal(other.to_string()),
        })
}
