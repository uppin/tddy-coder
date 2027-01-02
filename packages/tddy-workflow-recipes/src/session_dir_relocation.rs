use std::path::{Path, PathBuf};
use tddy_session_store_api::api::error::WorkflowError;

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

#[cfg(test)]
mod relocation_tests {

    use super::find_git_root;
    use super::relocate_session_dir;
    use std::fs;
    use tddy_testing_commons::temp_session_dir;

    // ── R4: valid suggestion moves directory ─────────────────────────────────

    #[test]
    fn relocate_moves_session_dir_to_the_suggested_path() {
        // Given
        let root = temp_session_dir("relocate-valid");
        fs::create_dir_all(root.join(".git")).unwrap();
        let output_dir = root.join("output");
        fs::create_dir_all(&output_dir).unwrap();
        let dir_name = "2026-03-08-my-feature";
        let staging = output_dir.join(dir_name);
        fs::create_dir_all(&staging).unwrap();
        fs::write(staging.join("SessionDoc.md"), "# Doc").unwrap();

        // When
        let result = relocate_session_dir(
            &tddy_fs_testing::DiskFs,
            &staging,
            "docs/plans/",
            dir_name,
            &output_dir,
        )
        .expect("valid suggestion should succeed");

        // Then
        let expected = root.join("docs/plans").join(dir_name);
        assert_eq!(
            result, expected,
            "final path should be at suggested location"
        );
        assert!(expected.exists(), "target directory should exist");
        assert!(
            expected.join("SessionDoc.md").exists(),
            "SessionDoc.md should be present at target"
        );
        let _ = fs::remove_dir_all(&root);
    }

    // ── R3: absolute-path suggestion falls back silently ──────────────────────

    #[test]
    fn relocate_falls_back_to_staging_when_suggestion_is_an_absolute_path() {
        // Given
        let root = temp_session_dir("relocate-absolute");
        let output_dir = root.join("output");
        fs::create_dir_all(&output_dir).unwrap();
        let dir_name = "2026-03-08-my-feature";
        let staging = output_dir.join(dir_name);
        fs::create_dir_all(&staging).unwrap();

        // When
        let result = relocate_session_dir(
            &tddy_fs_testing::DiskFs,
            &staging,
            "/tmp/evil",
            dir_name,
            &output_dir,
        )
        .expect("absolute path should fall back, not error");

        // Then
        assert_eq!(result, staging, "should fall back to staging path");
        let _ = fs::remove_dir_all(&root);
    }

    // ── R3: path traversal (dotdot) rejected ─────────────────────────────────

    #[test]
    fn relocate_falls_back_to_staging_when_suggestion_contains_dotdot() {
        // Given
        let root = temp_session_dir("relocate-dotdot");
        let output_dir = root.join("output");
        fs::create_dir_all(&output_dir).unwrap();
        let dir_name = "2026-03-08-my-feature";
        let staging = output_dir.join(dir_name);
        fs::create_dir_all(&staging).unwrap();

        // When
        let result = relocate_session_dir(
            &tddy_fs_testing::DiskFs,
            &staging,
            "../../outside",
            dir_name,
            &output_dir,
        )
        .expect("dotdot path should fall back, not error");

        // Then
        assert_eq!(result, staging, "dotdot path should fall back to staging");
        let _ = fs::remove_dir_all(&root);
    }

    // ── R3: empty / whitespace suggestion falls back ──────────────────────────

    #[test]
    fn relocate_falls_back_to_staging_when_suggestion_is_whitespace() {
        // Given
        let root = temp_session_dir("relocate-empty");
        let output_dir = root.join("output");
        fs::create_dir_all(&output_dir).unwrap();
        let dir_name = "2026-03-08-my-feature";
        let staging = output_dir.join(dir_name);
        fs::create_dir_all(&staging).unwrap();

        // When
        let result = relocate_session_dir(
            &tddy_fs_testing::DiskFs,
            &staging,
            "   ",
            dir_name,
            &output_dir,
        )
        .expect("whitespace suggestion should fall back, not error");

        // Then
        assert_eq!(
            result, staging,
            "whitespace-only suggestion should fall back"
        );
        let _ = fs::remove_dir_all(&root);
    }

    // ── R3: suggestion resolves to same path → no-op ──────────────────────────

    #[test]
    fn relocate_returns_staging_unchanged_when_suggestion_resolves_to_same_path() {
        // Given — no .git here → find_git_root falls back to output_dir.parent() == root.
        // Suggestion "output/" → root / "output" / dir_name == staging → noop.
        let root = temp_session_dir("relocate-same");
        let output_dir = root.join("output");
        fs::create_dir_all(&output_dir).unwrap();
        let dir_name = "2026-03-08-my-feature";
        let staging = output_dir.join(dir_name);
        fs::create_dir_all(&staging).unwrap();

        // When
        let result = relocate_session_dir(
            &tddy_fs_testing::DiskFs,
            &staging,
            "output/",
            dir_name,
            &output_dir,
        )
        .expect("same-path suggestion should be a noop, not error");

        // Then
        assert_eq!(result, staging, "same-path should return staging unchanged");
        assert!(
            staging.is_dir(),
            "staging directory should still exist as a real dir"
        );
        let _ = fs::remove_dir_all(&root);
    }

    // ── R2: find_git_root locates .git ancestor ───────────────────────────────

    #[test]
    fn find_git_root_returns_the_ancestor_containing_dot_git() {
        // Given
        let root = temp_session_dir("git-root-find");
        fs::create_dir_all(root.join(".git")).unwrap();
        let nested = root.join("a/b/c");
        fs::create_dir_all(&nested).unwrap();

        // When
        let found = find_git_root(&nested);

        // Then
        assert_eq!(found, root, "should return the ancestor that contains .git");
        let _ = fs::remove_dir_all(&root);
    }

    // ── R2: find_git_root falls back to parent when no .git found ─────────────

    #[test]
    fn find_git_root_falls_back_to_a_parent_directory_when_no_dot_git_exists() {
        // Given — `root` has no .git; temp dirs on supported platforms are outside any
        // git repo, so walking up from `nested` will not find one.
        let root = temp_session_dir("git-root-fallback");
        let nested = root.join("a");
        fs::create_dir_all(&nested).unwrap();

        // When
        let found = find_git_root(&nested);

        // Then — must not return `nested` itself; always walks at least one level up.
        assert_ne!(found, nested, "must not return the input directory itself");
        assert!(found.is_absolute(), "result must be an absolute path");
        assert!(found.is_dir(), "result must be an existing directory");
        let _ = fs::remove_dir_all(&root);
    }
}
