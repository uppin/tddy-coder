//! Lexical path helpers: git's own path handling never asks the file system what `..` means.

use std::path::{Component, Path, PathBuf};

/// `path` with `.` and `..` resolved lexically.
pub fn normalize(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                if !out.pop() {
                    out.push("..");
                }
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}

/// `path` relative to `base` (both absolute and normalized), with `..` where it must climb.
pub fn relative_to(path: &Path, base: &Path) -> PathBuf {
    let path: Vec<_> = path.components().collect();
    let base: Vec<_> = base.components().collect();
    let common = path.iter().zip(&base).take_while(|(a, b)| a == b).count();
    let mut out = PathBuf::new();
    for _ in common..base.len() {
        out.push("..");
    }
    for component in &path[common..] {
        out.push(component.as_os_str());
    }
    if out.as_os_str().is_empty() {
        out.push(".");
    }
    out
}

/// A `/`-separated string of `path`'s components (git paths are always `/`-separated).
pub fn slash(path: &Path) -> String {
    path.components()
        .map(|c| c.as_os_str().to_string_lossy().to_string())
        .collect::<Vec<_>>()
        .join("/")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dot_dot_components_are_resolved_lexically() {
        // Given / When
        let normalized = normalize(Path::new("/a/b/../c/./d"));
        // Then
        assert_eq!(normalized, PathBuf::from("/a/c/d"));
    }

    #[test]
    fn a_sibling_path_is_reached_by_climbing() {
        // Given / When
        let relative = relative_to(Path::new("/r/.git"), Path::new("/r/d"));
        // Then
        assert_eq!(relative, PathBuf::from("../.git"));
    }

    #[test]
    fn the_same_path_is_dot() {
        // Given / When
        let relative = relative_to(Path::new("/r"), Path::new("/r"));
        // Then
        assert_eq!(relative, PathBuf::from("."));
    }
}
