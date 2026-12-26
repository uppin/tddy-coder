//! Getting a worktree ready for a launch's per-session hooks file, on whichever host the worktree
//! is: `.tddy/hooks/` kept out of commits, and the daemon's entries released from the worktree-wide
//! file the hooks adapter used to write (`HooksAdapter::legacy_shared_file`).
//!
//! A claude-cli session's hooks are `<worktree>/.tddy/hooks/<session_id>/claude-settings.json`,
//! loaded with `--settings` and rendered again on every launch, start or resume
//! (`tddy_core::claude_hooks::session_file`). Before that, every session in a worktree shared its
//! `.claude/settings.local.json` and a resume never rewrote it, so the project-home session's
//! hooks reported to an orchestrator started in the same worktree, over the socket of a daemon that
//! had exited (reported 2026-11-21). Claude Code merges hooks from every settings source, so those
//! entries are released before the agent starts, or each hook would also fire as they say.

use std::path::Path;

use tddy_coding_agent_specs::slots::hooks::{adapter, LegacyRelease};
use tddy_coding_agent_specs::slots::RenderedSlots;
use tddy_coding_agent_specs::CodingAgentSpec;
use tddy_core::antigravity_hooks::ANTIGRAVITY_OVERLAY_ROOT;
use tddy_core::claude_hooks::session_file::SESSION_HOOKS_DIR;
use tddy_remote_shell::{ExecRequest, RemoteShell, RemoteShellError};
use tddy_rpc::Status;

use crate::cli_session_pointer::{inside_a_git_checkout, PointerHost};

/// Get `worktree`, on `host`, ready for the hooks `slots` hold, before they are written: when a
/// hooks file is under `.tddy/hooks/` or `.tddy/agy/` that directory is git-excluded, and the
/// adapter's legacy shared file, if it names one, has the daemon's entries released. On this host,
/// `as_user` (the session's user's shell on a supervised host) does it as that user.
pub(crate) async fn prepare_worktree_for_session_hooks(
    fs: &dyn tddy_fs_contract::Fs,
    spec: &CodingAgentSpec,
    worktree: &Path,
    slots: &RenderedSlots,
    host: &PointerHost,
    as_user: Option<&dyn RemoteShell>,
) -> Result<(), Status> {
    let patterns = exclude_patterns(worktree, slots);
    if patterns.is_empty() {
        return Ok(());
    }
    let adapter =
        adapter(&spec.agent.hooks.adapter).map_err(|e| Status::internal(e.to_string()))?;
    let legacy = adapter.legacy_shared_file(worktree);
    let release = |bytes: &[u8]| adapter.release_legacy_shared_file(bytes);
    match host {
        // A supervised user's worktree and repository are that user's: git and the writes run as
        // them, through the supervisor, never in this daemon.
        PointerHost::Local => match as_user {
            Some(shell) => {
                prepare_through(shell, worktree, &patterns, legacy.as_deref(), release).await
            }
            None => prepare_locally(fs, worktree, &patterns, legacy.as_deref(), release),
        },
        // The pointer in the user's own session home: the worktree is theirs too.
        PointerHost::AsUser(home) => {
            prepare_through(
                home.shell().as_ref(),
                worktree,
                &patterns,
                legacy.as_deref(),
                release,
            )
            .await
        }
        PointerHost::Ssh { shell } => {
            prepare_through(shell, worktree, &patterns, legacy.as_deref(), release).await
        }
        PointerHost::Remote { shell } => {
            prepare_through(
                shell.as_ref(),
                worktree,
                &patterns,
                legacy.as_deref(),
                release,
            )
            .await
        }
    }
}

/// The `info/exclude` lines that keep every session's hooks/overlay out of commits.
fn exclude_patterns(worktree: &Path, slots: &RenderedSlots) -> Vec<String> {
    [SESSION_HOOKS_DIR, ANTIGRAVITY_OVERLAY_ROOT]
        .into_iter()
        .filter(|dir| {
            let full = worktree.join(dir);
            slots.files.iter().any(|(path, _)| path.starts_with(&full))
        })
        .map(|dir| format!("/{dir}/"))
        .collect()
}

fn prepare_locally(
    fs: &dyn tddy_fs_contract::Fs,
    worktree: &Path,
    patterns: &[String],
    legacy: Option<&Path>,
    release: impl Fn(&[u8]) -> LegacyRelease,
) -> Result<(), Status> {
    if inside_a_git_checkout(worktree)? {
        for pattern in patterns {
            tddy_core::turn_files::exclude_from_git_on(
                &tddy_git_exec::resolved_git_program()
                    .map_err(|e| Status::internal(e.to_string()))?,
                fs,
                worktree,
                pattern,
            )
            .map_err(|e| Status::internal(e.to_string()))?;
        }
    }
    let Some(legacy) = legacy else {
        return Ok(());
    };
    let bytes = match fs.read(legacy) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(e) => {
            return Err(Status::internal(format!(
                "failed to read {} to release its hooks: {e}",
                legacy.display()
            )))
        }
    };
    match release(&bytes) {
        LegacyRelease::Keep => return Ok(()),
        LegacyRelease::Rewrite(bytes) => fs.write_atomic(legacy, bytes.as_ref(), None),
        LegacyRelease::Remove => fs.remove_file(legacy),
    }
    .map_err(|e| {
        Status::internal(format!(
            "failed to release the hooks in {}: {e}",
            legacy.display()
        ))
    })?;
    log::info!(
        target: "tddy_daemon::session_hooks",
        "released the daemon's hooks from {}",
        legacy.display()
    );
    Ok(())
}

async fn prepare_through(
    shell: &dyn RemoteShell,
    worktree: &Path,
    patterns: &[String],
    legacy: Option<&Path>,
    release: impl Fn(&[u8]) -> LegacyRelease,
) -> Result<(), Status> {
    // One command: exclude the hooks directory in a checkout, then print the legacy file when
    // there is one — nothing at all when there is not.
    let quoted_patterns = patterns
        .iter()
        .map(|pattern| quote(pattern))
        .collect::<Vec<_>>()
        .join(" ");
    let mut command = format!(
        "if exclude=$(git -C {worktree} rev-parse --path-format=absolute --git-path info/exclude 2>/dev/null); then \
         mkdir -p \"$(dirname \"$exclude\")\"; \
         for pattern in {patterns}; do grep -qxF \"$pattern\" \"$exclude\" 2>/dev/null || echo \"$pattern\" >> \"$exclude\"; done; fi",
        worktree = quote(&worktree.to_string_lossy()),
        patterns = quoted_patterns,
    );
    if let Some(legacy) = legacy {
        let path = quote(&legacy.to_string_lossy());
        command.push_str(&format!("; if [ -f {path} ]; then cat {path}; fi"));
    }
    let bytes = shell
        .exec(ExecRequest::new(command))
        .await
        .and_then(|output| output.success_or_exited())
        .map_err(|e| remote_status(&e))?
        .stdout;
    let Some(legacy) = legacy else {
        return Ok(());
    };
    let path = legacy.to_string_lossy();
    match release(&bytes) {
        LegacyRelease::Keep => return Ok(()),
        LegacyRelease::Rewrite(bytes) => shell
            .write_file(&path, &bytes, tddy_remote_shell::FileMode::TargetDefault)
            .await
            .map_err(|e| remote_status(&e))?,
        LegacyRelease::Remove => {
            shell
                .exec(ExecRequest::new(format!("rm -f {}", quote(&path))))
                .await
                .and_then(|output| output.success_or_exited())
                .map_err(|e| remote_status(&e))?;
        }
    }
    log::info!(
        target: "tddy_daemon::session_hooks",
        "released the daemon's hooks from {path} on {}",
        shell.address()
    );
    Ok(())
}

fn quote(value: &str) -> String {
    tddy_core::claude_hooks::shell_quote(value)
}

fn remote_status(error: &RemoteShellError) -> Status {
    match error {
        RemoteShellError::TimedOut { .. } => Status::deadline_exceeded(error.to_string()),
        other => Status::internal(other.to_string()),
    }
}

#[cfg(test)]
mod tests;
