//! Remote-tracking branch listing, default-remote detection, and path canonicalization driven
//! through a [`RemoteShell`].
//!
//! Companion to [`crate::as_user_worktree`]: on a supervised host (`daemon_user != os_user`),
//! inspecting a user's repository in-process fails git's ownership check ("detected dubious
//! ownership") and cannot traverse a `0700` home directory. Every git probe and path probe here
//! executes through `shell` as the session's OS user.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use tddy_remote_shell_api::api::{ExecRequest, RemoteShell};

use crate::ssh_exec::shell_single_quote;
use crate::validate_chain_pr_integration_base_ref;

fn path_str(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

/// Parse `git branch -r --sort=-committerdate --format=%(refname:short)` stdout for `remote`.
///
/// Excludes `<remote>/HEAD`, any ref outside `<remote>/`, and any entry that fails
/// [`validate_chain_pr_integration_base_ref`]; deduplicates, skips `skip` qualifying refs,
/// and returns at most `limit` entries.
#[must_use]
pub fn parse_recent_remote_branches(
    stdout: &str,
    remote: &str,
    skip: usize,
    limit: usize,
) -> Vec<String> {
    if limit == 0 {
        return Vec::new();
    }
    let remote_prefix = format!("{remote}/");
    let head_ref = format!("{remote}/HEAD");
    let mut seen: HashSet<String> = HashSet::new();
    let mut skip_remaining = skip;
    let mut out: Vec<String> = Vec::new();
    for line in stdout.lines() {
        let line = line.trim();
        if line.is_empty() || line == head_ref || !line.starts_with(&remote_prefix) {
            continue;
        }
        if validate_chain_pr_integration_base_ref(line).is_err() {
            continue;
        }
        let line = line.to_string();
        if !seen.insert(line.clone()) {
            continue;
        }
        if skip_remaining > 0 {
            skip_remaining -= 1;
            continue;
        }
        out.push(line);
        if out.len() >= limit {
            break;
        }
    }
    out
}

/// Detect the main worktree's tracked remote name via `git -C <repo_root> rev-parse --abbrev-ref
/// '@{upstream}'` through `shell`.
///
/// Returns `Ok(None)` when the command exits non-zero (detached HEAD or no upstream configured)
/// and `Err` on transport failure (never swallowed into a fallback).
pub async fn detect_default_remote_name_via_shell(
    shell: &dyn RemoteShell,
    repo_root: &Path,
) -> Result<Option<String>, String> {
    let command = format!(
        "git -C {} rev-parse --abbrev-ref '@{{upstream}}'",
        shell_single_quote(&path_str(repo_root))
    );
    let out = shell
        .exec(ExecRequest::new(command))
        .await
        .map_err(|e| e.to_string())?;
    if out.status != 0 {
        return Ok(None);
    }
    let upstream = String::from_utf8_lossy(&out.stdout).trim().to_string();
    Ok(upstream
        .split_once('/')
        .filter(|(remote, _)| !remote.is_empty() && upstream != "HEAD")
        .map(|(remote, _)| remote.to_string()))
}

/// List remote-tracking branches under `<remote>/`, most recent commit first, up to `limit`
/// entries, through `shell`.
pub async fn list_recent_remote_branches_via_shell(
    shell: &dyn RemoteShell,
    repo_root: &Path,
    remote: &str,
    limit: usize,
) -> Result<Vec<String>, String> {
    if limit == 0 {
        return Ok(Vec::new());
    }
    let command = format!(
        "git -C {} branch -r --sort=-committerdate --format='%(refname:short)'",
        shell_single_quote(&path_str(repo_root))
    );
    let out = shell
        .exec(ExecRequest::new(command))
        .await
        .map_err(|e| e.to_string())?;
    if out.status != 0 {
        let stderr = String::from_utf8_lossy(&out.stderr);
        return Err(format!("git branch -r failed: {}", stderr.trim()));
    }
    let stdout = String::from_utf8_lossy(&out.stdout);
    Ok(parse_recent_remote_branches(&stdout, remote, 0, limit))
}

/// Canonicalize directory `path` from `shell`'s OS-user vantage point (`cd <path> && pwd -P`),
/// returning the resolved absolute path.
pub async fn canonicalize_dir_via_shell(
    shell: &dyn RemoteShell,
    path: &Path,
) -> Result<PathBuf, String> {
    let command = format!("cd {} && pwd -P", shell_single_quote(&path_str(path)));
    let out = shell
        .exec(ExecRequest::new(command))
        .await
        .map_err(|e| e.to_string())?;
    if out.status != 0 {
        let stderr = String::from_utf8_lossy(&out.stderr);
        return Err(format!(
            "cannot canonicalize {}: {}",
            path.display(),
            stderr.trim()
        ));
    }
    let resolved = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if resolved.is_empty() {
        return Err(format!(
            "cannot canonicalize {}: empty pwd output",
            path.display()
        ));
    }
    Ok(PathBuf::from(resolved))
}
