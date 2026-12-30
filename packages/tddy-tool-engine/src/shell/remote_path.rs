//! The containment rule for a remote worktree.

use std::path::{Component, Path};

/// Contain `arg_path` against an absolute worktree root on the SSH target (string paths only).
pub(super) fn contain_remote_path(remote_root: &str, arg_path: &str) -> Result<String, String> {
    let root = remote_root.trim().trim_end_matches('/');
    if root.is_empty() {
        return Err("remote worktree root is empty".to_string());
    }

    let candidate = if arg_path.starts_with('/') {
        arg_path.to_string()
    } else {
        format!("{}/{}", root, arg_path.trim_start_matches('/'))
    };

    for component in Path::new(&candidate).components() {
        if component == Component::ParentDir {
            return Err(format!("path contains '..' component: {candidate}"));
        }
    }

    let normalized = candidate.replace("//", "/");
    if normalized != root && !normalized.starts_with(&format!("{}/", root)) {
        return Err(format!("resolved path escapes worktree: {normalized}"));
    }
    Ok(normalized)
}

#[cfg(test)]
mod tests {
    use super::*;

    const ROOT: &str = "/srv/worktree";

    #[test]
    fn a_relative_path_is_joined_to_the_root() {
        // When
        let contained = contain_remote_path(ROOT, "src/lib.rs");

        // Then
        assert_eq!(contained, Ok("/srv/worktree/src/lib.rs".to_string()));
    }

    #[test]
    fn a_path_climbing_with_dot_dot_is_refused() {
        // When
        let refused = contain_remote_path(ROOT, "src/../../etc/passwd").unwrap_err();

        // Then
        assert!(refused.contains("'..'"), "{refused}");
    }

    #[test]
    fn a_sibling_sharing_the_roots_prefix_is_refused() {
        // When
        let refused = contain_remote_path(ROOT, "/srv/worktree-other/file").unwrap_err();

        // Then
        assert!(refused.contains("escapes worktree"), "{refused}");
    }
}
