//! The work tree: reading what is on disk as index-style entries, finding untracked paths, and
//! writing or removing files to match a tree.

use std::fs;
use std::path::Path;

use crate::fail::{Fail, R};
use crate::ignore::Ignore;
use crate::oid::Oid;
use crate::repo::Repo;
use crate::store::Kind;
use crate::tree::{Entry, Flat, MODE_EXEC, MODE_FILE, MODE_GITLINK, MODE_LINK};

/// Whether the directory `dir` is the root of another repository.
pub fn is_nested_repo(dir: &Path) -> bool {
    dir.join(".git").exists()
}

/// What is at `rel` in the work tree as an entry — id computed, nothing stored; `None` if absent.
pub fn read_entry(repo: &Repo, rel: &str) -> R<Option<Entry>> {
    read_entry_with(repo, rel, false)
}

/// [`read_entry`], storing the blob.
pub fn store_entry(repo: &Repo, rel: &str) -> R<Option<Entry>> {
    read_entry_with(repo, rel, true)
}

fn read_entry_with(repo: &Repo, rel: &str, store: bool) -> R<Option<Entry>> {
    let path = repo.work_tree()?.join(rel);
    let Ok(meta) = fs::symlink_metadata(&path) else {
        return Ok(None);
    };
    let (mode, body) = if meta.file_type().is_symlink() {
        let target = fs::read_link(&path)?;
        (
            MODE_LINK,
            target.to_string_lossy().into_owned().into_bytes(),
        )
    } else if meta.is_dir() {
        if is_nested_repo(&path) {
            return Err(Fail::refuse(format!(
                "`{rel}` is a nested repository; the stub does not record gitlinks (TODO(git-stub-local))"
            )));
        }
        return Ok(None);
    } else {
        (
            if is_executable(&meta) {
                MODE_EXEC
            } else {
                MODE_FILE
            },
            fs::read(&path)?,
        )
    };
    let oid = if store {
        repo.store.write(Kind::Blob, &body)?
    } else {
        Oid::of_object("blob", &body)
    };
    Ok(Some(Entry { mode, oid }))
}

#[cfg(unix)]
fn is_executable(meta: &fs::Metadata) -> bool {
    use std::os::unix::fs::PermissionsExt;
    meta.permissions().mode() & 0o100 != 0
}

#[cfg(not(unix))]
fn is_executable(_meta: &fs::Metadata) -> bool {
    false
}

/// An untracked path: a file, a symlink, or (collapsed) a directory ending in `/`.
pub fn untracked(repo: &Repo, index: &Flat, ignore: Option<&Ignore>, all: bool) -> R<Vec<String>> {
    let mut found = Vec::new();
    scan(repo, index, ignore, all, "", &mut found)?;
    found.sort();
    Ok(found)
}

fn has_tracked_under(index: &Flat, dir: &str) -> bool {
    index
        .range(dir.to_string()..)
        .next()
        .is_some_and(|(k, _)| k.starts_with(dir))
}

fn scan(
    repo: &Repo,
    index: &Flat,
    ignore: Option<&Ignore>,
    all: bool,
    rel_dir: &str,
    out: &mut Vec<String>,
) -> R<()> {
    let abs = repo.work_tree()?.join(rel_dir);
    let mut names: Vec<_> = fs::read_dir(&abs)?
        .filter_map(Result::ok)
        .map(|e| e.file_name().to_string_lossy().to_string())
        .filter(|n| n != ".git")
        .collect();
    names.sort();
    for name in names {
        let rel = format!("{rel_dir}{name}");
        let path = abs.join(&name);
        let is_dir = fs::symlink_metadata(&path)?.is_dir();
        if !is_dir {
            if !index.contains_key(&rel) && !ignore.is_some_and(|i| i.is_ignored(&rel, false)) {
                out.push(rel);
            }
            continue;
        }
        scan_directory(repo, index, ignore, all, &rel, out)?;
    }
    Ok(())
}

fn scan_directory(
    repo: &Repo,
    index: &Flat,
    ignore: Option<&Ignore>,
    all: bool,
    rel: &str,
    out: &mut Vec<String>,
) -> R<()> {
    let dir = format!("{rel}/");
    let abs = repo.work_tree()?.join(rel);
    let tracked =
        has_tracked_under(index, &dir) || index.get(rel).is_some_and(|e| e.mode == MODE_GITLINK);
    if !tracked && ignore.is_some_and(|i| i.is_ignored(rel, true)) {
        return Ok(());
    }
    if is_nested_repo(&abs) {
        if !tracked {
            out.push(dir);
        }
        return Ok(());
    }
    let mut inside = Vec::new();
    scan(repo, index, ignore, all, &dir, &mut inside)?;
    if tracked || all {
        out.extend(inside);
    } else if !inside.is_empty() {
        out.push(dir);
    }
    Ok(())
}

/// Write `entry` at `rel` in the work tree, replacing a file or symlink that is there.
pub fn write_entry(repo: &Repo, rel: &str, entry: &Entry) -> R<()> {
    let path = repo.work_tree()?.join(rel);
    clear_obstacles(repo, rel)?;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let object = repo.store.get(&entry.oid)?;
    if fs::symlink_metadata(&path).is_ok() {
        fs::remove_file(&path)?;
    }
    if entry.mode == MODE_LINK {
        return symlink(&String::from_utf8_lossy(&object.body), &path);
    }
    fs::write(&path, &object.body)?;
    set_executable(&path, entry.mode == MODE_EXEC)
}

#[cfg(unix)]
fn symlink(target: &str, path: &Path) -> R<()> {
    std::os::unix::fs::symlink(target, path)?;
    Ok(())
}

#[cfg(not(unix))]
fn symlink(_target: &str, _path: &Path) -> R<()> {
    Err(Fail::refuse("symlinks are not supported on this platform"))
}

#[cfg(unix)]
fn set_executable(path: &Path, exec: bool) -> R<()> {
    use std::os::unix::fs::PermissionsExt;
    let mode = if exec { 0o755 } else { 0o644 };
    fs::set_permissions(path, fs::Permissions::from_mode(mode))?;
    Ok(())
}

#[cfg(not(unix))]
fn set_executable(_path: &Path, _exec: bool) -> R<()> {
    Ok(())
}

/// A file standing where `rel` needs a directory above it, or an empty directory where `rel` needs
/// a file, is removed.
fn clear_obstacles(repo: &Repo, rel: &str) -> R<()> {
    let work_tree = repo.work_tree()?;
    let mut prefix = String::new();
    let parts: Vec<&str> = rel.split('/').collect();
    for part in &parts[..parts.len() - 1] {
        prefix.push_str(part);
        let path = work_tree.join(&prefix);
        if fs::symlink_metadata(&path).is_ok_and(|m| !m.is_dir()) {
            fs::remove_file(&path)?;
        }
        prefix.push('/');
    }
    let path = work_tree.join(rel);
    if path.is_dir() && !is_nested_repo(&path) {
        let _ = fs::remove_dir(&path);
    }
    Ok(())
}

/// Remove the file at `rel` and any directories it leaves empty (never the work tree itself).
pub fn remove_path(repo: &Repo, rel: &str) -> R<()> {
    let work_tree = repo.work_tree()?;
    let path = work_tree.join(rel);
    if fs::symlink_metadata(&path).is_ok_and(|m| !m.is_dir()) {
        fs::remove_file(&path)?;
    }
    let mut dir = path.parent().map(Path::to_path_buf);
    while let Some(d) = dir {
        if d == work_tree || fs::remove_dir(&d).is_err() {
            break;
        }
        dir = d.parent().map(Path::to_path_buf);
    }
    Ok(())
}
