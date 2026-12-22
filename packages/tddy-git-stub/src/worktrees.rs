//! The worktrees of a repository: the main one and the linked ones under `<common>/worktrees/`.

use std::fs;
use std::path::PathBuf;

use crate::fail::R;
use crate::head::{self, Head};
use crate::paths::normalize;
use crate::repo::Repo;

#[derive(Clone, Debug)]
pub struct Worktree {
    pub path: PathBuf,
    /// The directory holding this worktree's `HEAD` (the common one for the main worktree).
    pub git_dir: PathBuf,
    pub head: Head,
    pub is_main: bool,
    pub bare: bool,
    pub locked: Option<String>,
    /// The checkout is gone from disk (`worktree prune` would drop it).
    pub prunable: bool,
}

/// Every worktree, the main one first, then the linked ones by name.
pub fn list(repo: &Repo) -> R<Vec<Worktree>> {
    let mut all = Vec::new();
    let bare = repo.config.bool("core.bare") == Some(true);
    let main_path = if bare {
        repo.common_dir.clone()
    } else {
        repo.common_dir
            .parent()
            .map(PathBuf::from)
            .unwrap_or_default()
    };
    let main_head = head::with_oid(repo, head::read_at_dir(&repo.common_dir)?)?;
    all.push(Worktree {
        path: main_path,
        git_dir: repo.common_dir.clone(),
        head: main_head,
        is_main: true,
        bare,
        locked: None,
        prunable: false,
    });
    let mut names: Vec<String> = fs::read_dir(repo.common_dir.join("worktrees"))
        .map(|dir| {
            dir.filter_map(Result::ok)
                .map(|e| e.file_name().to_string_lossy().to_string())
                .collect()
        })
        .unwrap_or_default();
    names.sort();
    for name in names {
        let admin = repo.common_dir.join("worktrees").join(&name);
        let Ok(gitdir_text) = fs::read_to_string(admin.join("gitdir")) else {
            continue;
        };
        let dot_git = normalize(&PathBuf::from(gitdir_text.trim()));
        let path = dot_git.parent().map(PathBuf::from).unwrap_or_default();
        all.push(Worktree {
            prunable: !dot_git.exists(),
            locked: fs::read_to_string(admin.join("locked"))
                .ok()
                .map(|r| r.trim().to_string()),
            head: head::with_oid(repo, head::read_at_dir(&admin)?)?,
            git_dir: admin,
            path,
            is_main: false,
            bare: false,
        });
    }
    Ok(all)
}

/// The path of another worktree (not the current one) that has branch `full_ref` checked out.
pub fn checked_out_elsewhere(repo: &Repo, full_ref: &str) -> R<Option<PathBuf>> {
    Ok(list(repo)?
        .into_iter()
        .filter(|w| w.git_dir != repo.git_dir)
        .find(|w| matches!(&w.head, Head::Branch { name, .. } if name == full_ref))
        .map(|w| w.path))
}

/// The path of any worktree (the current one included) that has branch `full_ref` checked out.
pub fn checked_out_anywhere(repo: &Repo, full_ref: &str) -> R<Option<PathBuf>> {
    Ok(list(repo)?
        .into_iter()
        .find(|w| matches!(&w.head, Head::Branch { name, .. } if name == full_ref))
        .map(|w| w.path))
}
