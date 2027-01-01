use crate::error::WorkflowError;
use std::path::{Path, PathBuf};

/// Walk up from `dir` looking for a `.git` directory.
/// Falls back to `dir`'s parent if none found (or to `dir` itself if it has no parent).
#[allow(dead_code)] // Used by relocation_tests; will be used when PlanTask implements plan_dir_suggestion
pub fn find_git_root(dir: &Path) -> PathBuf {
    let mut current = dir.to_path_buf();
    loop {
        if current.join(".git").exists() {
            log::debug!("[find_git_root] found .git at {:?}", current);
            return current;
        }
        match current.parent() {
            Some(parent) if parent != current => {
                current = parent.to_path_buf();
            }
            _ => break,
        }
    }
    // R2 fallback: return dir's immediate parent (or dir itself if no parent)
    log::debug!(
        "[find_git_root] no .git found, falling back to parent of {:?}",
        dir
    );
    dir.parent()
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| dir.to_path_buf())
}

/// Recursively copy `src` directory to `dst`. Used for cross-device moves (R4).
#[allow(dead_code)] // Used by relocate_session_dir; will be used when PlanTask implements plan_dir_suggestion
fn copy_dir_recursive(
    fs: &dyn tddy_fs_contract::Fs,
    src: &Path,
    dst: &Path,
) -> std::io::Result<()> {
    fs.create_dir_all(dst)?;
    for src_path in fs.read_dir(src)? {
        let file_name = src_path
            .file_name()
            .ok_or_else(|| std::io::Error::other("read_dir entry without a file name"))?;
        let dst_path = dst.join(file_name);
        if fs.metadata_follow(&src_path)?.kind == tddy_fs_contract::FsKind::Dir {
            copy_dir_recursive(fs, &src_path, &dst_path)?;
        } else {
            fs.copy(&src_path, &dst_path)?;
        }
    }
    Ok(())
}

/// Relocate the plan directory from the staging location to the path suggested by the agent.
///
/// # Arguments
/// * `staging` – current (staging) path of the plan directory
/// * `suggestion` – raw `plan_dir_suggestion` string from the agent
/// * `dir_name` – the bare directory name (e.g. `"2026-03-08-my-feature"`)
/// * `output_dir` – the original output directory (used to find the git root)
///
/// Returns the final path.  On any invalid suggestion the function falls back to `staging`
/// and returns `Ok(staging.to_path_buf())` — it never returns `Err` for validation failures.
#[allow(dead_code)] // Used by relocation_tests; will be used when PlanTask implements plan_dir_suggestion
pub(super) fn relocate_session_dir(
    fs: &dyn tddy_fs_contract::Fs,
    staging: &Path,
    suggestion: &str,
    dir_name: &str,
    output_dir: &Path,
) -> Result<PathBuf, WorkflowError> {
    // R3: Reject empty / whitespace-only suggestions
    let suggestion = suggestion.trim();
    if suggestion.is_empty() {
        log::debug!("[relocate_session_dir] empty suggestion → falling back to staging");
        return Ok(staging.to_path_buf());
    }

    // R3: Reject absolute paths
    if std::path::Path::new(suggestion).is_absolute() {
        log::debug!(
            "[relocate_session_dir] absolute path rejected: {}",
            suggestion
        );
        return Ok(staging.to_path_buf());
    }

    // R3: Reject paths containing `..`
    if suggestion.contains("..") {
        log::debug!(
            "[relocate_session_dir] dotdot path rejected: {}",
            suggestion
        );
        return Ok(staging.to_path_buf());
    }

    // R2: Find the git root relative to the output directory
    let git_root = find_git_root(output_dir);
    log::debug!("[relocate_session_dir] git_root={:?}", git_root);

    // Build the target: git_root / suggestion (stripped trailing slash) / dir_name
    let target = git_root
        .join(suggestion.trim_end_matches('/'))
        .join(dir_name);
    log::debug!(
        "[relocate_session_dir] staging={:?} target={:?}",
        staging,
        target
    );

    // R3: If the suggestion resolves to the same path as staging → no-op
    if target == staging {
        log::debug!("[relocate_session_dir] target == staging → no-op");
        return Ok(staging.to_path_buf());
    }

    // R3: If target already exists → error with a clear message
    if fs.exists(&target) {
        return Err(WorkflowError::WriteFailed(format!(
            "relocate_session_dir: target directory already exists: {}",
            target.display()
        )));
    }

    // Create parent directories for the target
    if let Some(parent) = target.parent() {
        fs.create_dir_all(parent)
            .map_err(|e| WorkflowError::WriteFailed(format!("create target parent dirs: {}", e)))?;
    }

    // R4: Try a fast rename first; on cross-device failure fall back to copy+delete
    if fs.rename(staging, &target).is_err() {
        log::debug!(
            "[relocate_session_dir] rename failed (cross-device?), falling back to copy+delete"
        );
        copy_dir_recursive(fs, staging, &target)
            .map_err(|e| WorkflowError::WriteFailed(format!("copy staging dir: {}", e)))?;
        fs.remove_dir_all(staging).map_err(|e| {
            WorkflowError::WriteFailed(format!("remove staging dir after copy: {}", e))
        })?;
    }

    log::debug!(
        "[relocate_session_dir] relocated {:?} → {:?}",
        staging,
        target
    );
    Ok(target)
}
