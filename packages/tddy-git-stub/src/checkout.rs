//! Moving the work tree and the index from one tree to another, the way `checkout`, `switch`,
//! `reset --hard` and `worktree add` do — refusing, like git, to lose local changes.

use std::collections::BTreeSet;

use crate::fail::{Fail, R};
use crate::repo::Repo;
use crate::tree::{Entry, Flat};
use crate::workdir;

/// What a path's local state means for a switch.
enum Collision {
    None,
    Modified,
    Untracked,
}

/// Switch from `old` (what HEAD held) to `new`, keeping local changes that do not collide.
/// `index` is updated in place; the caller saves it.
pub fn switch_tree(repo: &Repo, old: &Flat, new: &Flat, index: &mut Flat, force: bool) -> R<()> {
    let paths: BTreeSet<&String> = old.keys().chain(new.keys()).collect();
    let (mut changed, mut modified, mut untracked) = (Vec::new(), Vec::new(), Vec::new());
    for path in paths {
        let (before, after) = (old.get(path), new.get(path));
        if before == after || index.get(path) == after {
            continue;
        }
        changed.push(path.clone());
        if force {
            continue;
        }
        match collision(repo, path, before, index.get(path), after)? {
            Collision::None => {}
            Collision::Modified => modified.push(path.clone()),
            Collision::Untracked => untracked.push(path.clone()),
        }
    }
    refuse_collisions(&modified, &untracked)?;
    apply(repo, &changed, new, index)
}

fn collision(
    repo: &Repo,
    path: &str,
    before: Option<&Entry>,
    staged: Option<&Entry>,
    after: Option<&Entry>,
) -> R<Collision> {
    let on_disk = workdir::read_entry(repo, path)?;
    Ok(match (before, staged) {
        (None, None) if on_disk.is_some() => Collision::Untracked,
        (None, None) => Collision::None,
        // Already deleted from disk, and the target deletes it too.
        (_, Some(_)) if after.is_none() && on_disk.is_none() && staged == before => Collision::None,
        _ if staged != before || on_disk.as_ref() != staged => Collision::Modified,
        _ => Collision::None,
    })
}

fn refuse_collisions(modified: &[String], untracked: &[String]) -> R<()> {
    let list = |paths: &[String]| paths.iter().map(|p| format!("\t{p}\n")).collect::<String>();
    if !modified.is_empty() {
        return Err(Fail::Raw(
            1,
            format!(
                "error: Your local changes to the following files would be overwritten by checkout:\n{}Please commit your changes or stash them before you switch branches.\nAborting\n",
                list(modified)
            ),
        ));
    }
    if !untracked.is_empty() {
        return Err(Fail::Raw(
            1,
            format!(
                "error: The following untracked working tree files would be overwritten by checkout:\n{}Please move or remove them before you switch branches.\nAborting\n",
                list(untracked)
            ),
        ));
    }
    Ok(())
}

fn apply(repo: &Repo, changed: &[String], new: &Flat, index: &mut Flat) -> R<()> {
    for path in changed.iter().filter(|p| !new.contains_key(*p)) {
        workdir::remove_path(repo, path)?;
        index.remove(path);
    }
    for path in changed.iter().filter(|p| new.contains_key(*p)) {
        let entry = new[path];
        workdir::write_entry(repo, path, &entry)?;
        index.insert(path.clone(), entry);
    }
    Ok(())
}

/// `reset --hard`: make the index and the tracked files equal `new`; untracked files stay.
pub fn reset_hard(repo: &Repo, new: &Flat, index: &mut Flat) -> R<()> {
    let gone: Vec<String> = index
        .keys()
        .filter(|p| !new.contains_key(*p))
        .cloned()
        .collect();
    for path in gone {
        workdir::remove_path(repo, &path)?;
    }
    for (path, entry) in new {
        if workdir::read_entry(repo, path)?.as_ref() != Some(entry) {
            workdir::write_entry(repo, path, entry)?;
        }
    }
    *index = new.clone();
    Ok(())
}
