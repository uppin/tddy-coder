//! Pure worktree path rules of a git caller: where worktrees live and what a path under them
//! is. None of these spawn `git`, so they live in the interface as free functions.

use std::path::{Path, PathBuf};

/// Path to the worktrees directory under repo root.
pub fn worktree_dir(repo_root: &Path) -> PathBuf {
    repo_root.join(".worktrees")
}

/// The path segments of `path` after its `.worktrees` component: `Some` with the project segment
/// and the components after it when the path names something under a `.worktrees/<project>/` area,
/// `None` otherwise.
fn segments_under_a_worktrees_project(
    path: &Path,
) -> Option<(std::ffi::OsString, std::path::Components<'_>)> {
    let mut components = path.components();
    while let Some(component) = components.next() {
        if component.as_os_str() == ".worktrees" {
            let project = components.next()?;
            return Some((project.as_os_str().to_os_string(), components));
        }
    }
    None
}

/// Whether `path` sits inside a project's home area — a session's own detached checkout at
/// `<repo>/.worktrees/<project>/homes/<session_id>`, or the legacy shared `<repo>/.worktrees/
/// <project>/home`. A home checkout belongs to the session it was cut for, so branch resolution
/// never returns one and a start never places another session in it.
pub fn is_home_checkout(path: &Path) -> bool {
    let Some((_, mut after_project)) = segments_under_a_worktrees_project(path) else {
        return false;
    };
    let Some(area) = after_project.next() else {
        return false;
    };
    match area.as_os_str().to_str() {
        Some("homes") => after_project.next().is_some(),
        Some("home") => true,
        _ => false,
    }
}

/// The id of the session whose own home checkout `path` is (`…/.worktrees/<project>/homes/
/// <session_id>`), `None` for the legacy shared home (`…/home`) and for anything that is not a
/// home checkout.
pub fn home_checkout_session_id(path: &Path) -> Option<String> {
    let (_, mut after_project) = segments_under_a_worktrees_project(path)?;
    let area = after_project.next()?;
    if area.as_os_str() != "homes" {
        return None;
    }
    after_project
        .next()
        .map(|id| id.as_os_str().to_string_lossy().into_owned())
}
