//! References: loose files only (`HEAD`, `refs/heads/…`, `refs/tags/…`, `refs/remotes/…`), either
//! an object id or a symbolic `ref: <name>`.

use std::fs;
use std::path::{Path, PathBuf};

use crate::fail::{Fail, R};
use crate::oid::Oid;
use crate::repo::Repo;
use crate::store::write_atomically;

/// What a ref file holds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RefValue {
    Direct(Oid),
    Symbolic(String),
}

/// A listed ref.
#[derive(Clone, Debug)]
pub struct RefInfo {
    pub name: String,
    pub oid: Oid,
    /// The ref this one points at, when it is symbolic.
    pub symref: Option<String>,
}

const MAX_SYMREF_DEPTH: usize = 5;

fn path_of(repo: &Repo, name: &str) -> PathBuf {
    repo.git_path(name)
}

/// The `(name, id)` pairs in `packed-refs`, peeled lines and comments skipped.
/// A missing file is an empty list, never an error.
pub fn packed(repo: &Repo) -> R<Vec<(String, Oid)>> {
    let text = match fs::read_to_string(repo.common_dir.join("packed-refs")) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(e.into()),
    };
    let mut found = Vec::new();
    for line in text.lines() {
        if line.starts_with('#') || line.starts_with('^') {
            continue;
        }
        if let Some((hex, name)) = line.split_once(' ') {
            if let Some(oid) = Oid::from_hex(hex.trim()) {
                found.push((name.trim().to_string(), oid));
            }
        }
    }
    Ok(found)
}

/// The raw content of ref `name` in this worktree's view: the loose file when there
/// is one, else the `packed-refs` entry (git's own precedence).
pub fn read_raw(repo: &Repo, name: &str) -> R<Option<RefValue>> {
    match read_raw_at(&path_of(repo, name))? {
        Some(value) => Ok(Some(value)),
        None => Ok(packed(repo)?
            .into_iter()
            .find(|(n, _)| n == name)
            .map(|(_, oid)| RefValue::Direct(oid))),
    }
}

/// The raw content of the ref file `path`.
pub fn read_raw_at(path: &Path) -> R<Option<RefValue>> {
    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(_) if path.is_dir() => return Ok(None),
        Err(e) => return Err(e.into()),
    };
    let text = text.trim_end();
    if let Some(target) = text.strip_prefix("ref: ") {
        return Ok(Some(RefValue::Symbolic(target.trim().to_string())));
    }
    match Oid::from_hex(text) {
        Some(oid) => Ok(Some(RefValue::Direct(oid))),
        None => Err(Fail::fatal(format!(
            "bad ref content in {}",
            path.display()
        ))),
    }
}

/// The id `name` finally points at, following symbolic refs; `None` when missing or unborn.
pub fn resolve(repo: &Repo, name: &str) -> R<Option<Oid>> {
    Ok(resolve_full(repo, name)?.map(|(_, oid)| oid))
}

/// Like [`resolve`], also naming the last ref in the chain.
pub fn resolve_full(repo: &Repo, name: &str) -> R<Option<(String, Oid)>> {
    let mut current = name.to_string();
    for _ in 0..MAX_SYMREF_DEPTH {
        match read_raw(repo, &current)? {
            None => return Ok(None),
            Some(RefValue::Direct(oid)) => return Ok(Some((current, oid))),
            Some(RefValue::Symbolic(target)) => current = target,
        }
    }
    Err(Fail::fatal(format!(
        "symbolic ref {name} is too deeply nested"
    )))
}

/// Where a write to `name` lands: the end of its symbolic chain (an unborn branch for `HEAD`).
pub fn final_name(repo: &Repo, name: &str) -> R<String> {
    let mut current = name.to_string();
    for _ in 0..MAX_SYMREF_DEPTH {
        match read_raw(repo, &current)? {
            Some(RefValue::Symbolic(target)) => current = target,
            _ => return Ok(current),
        }
    }
    Err(Fail::fatal(format!(
        "symbolic ref {name} is too deeply nested"
    )))
}

/// Point ref `name` itself at `oid`.
pub fn write_direct(repo: &Repo, name: &str, oid: &Oid) -> R<()> {
    check_no_conflict(repo, name)?;
    write_atomically(&path_of(repo, name), format!("{oid}\n").as_bytes())?;
    Ok(())
}

/// Make ref `name` symbolic, pointing at `target`.
pub fn write_symbolic(repo: &Repo, name: &str, target: &str) -> R<()> {
    write_atomically(&path_of(repo, name), format!("ref: {target}\n").as_bytes())?;
    Ok(())
}

/// Rewrite `packed-refs` without `name`; whether it held the ref.
fn delete_packed(repo: &Repo, name: &str) -> R<bool> {
    let path = repo.common_dir.join("packed-refs");
    let text = match fs::read_to_string(&path) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(false),
        Err(e) => return Err(e.into()),
    };
    let mut kept = String::new();
    let mut existed = false;
    let mut previous_was_named = false;
    for line in text.lines() {
        if line.starts_with('^') && previous_was_named {
            previous_was_named = false;
            continue;
        }
        previous_was_named = false;
        if !line.starts_with('#') && line.split_once(' ').is_some_and(|(_, n)| n.trim() == name) {
            existed = true;
            previous_was_named = true;
            continue;
        }
        kept.push_str(line);
        kept.push('\n');
    }
    if existed {
        write_atomically(&path, kept.as_bytes())?;
    }
    Ok(existed)
}

/// Remove ref `name`, loose and packed; whether it existed.
pub fn delete(repo: &Repo, name: &str) -> R<bool> {
    let packed_existed = delete_packed(repo, name)?;
    let path = path_of(repo, name);
    if !path.is_file() {
        return Ok(packed_existed);
    }
    fs::remove_file(&path)?;
    let stop = repo.common_dir.join("refs");
    let mut dir = path.parent().map(Path::to_path_buf);
    while let Some(d) = dir {
        if d == stop || fs::remove_dir(&d).is_err() {
            break;
        }
        dir = d.parent().map(Path::to_path_buf);
    }
    Ok(true)
}

/// A directory/file conflict with an existing ref is git's "cannot lock ref" error.
fn check_no_conflict(repo: &Repo, name: &str) -> R<()> {
    let path = path_of(repo, name);
    if path.is_dir() {
        let inside = list(repo, &format!("{name}/"))?;
        if let Some(first) = inside.first() {
            return Err(Fail::fatal(format!(
                "cannot lock ref '{name}': '{}' exists; cannot create '{name}'",
                first.name
            )));
        }
        fs::remove_dir_all(&path)?;
    }
    let mut parts: Vec<&str> = name.split('/').collect();
    parts.pop();
    let mut prefix = String::new();
    for part in parts {
        prefix.push_str(part);
        if path_of(repo, &prefix).is_file() {
            return Err(Fail::fatal(format!(
                "cannot lock ref '{name}': '{prefix}' exists; cannot create '{name}'"
            )));
        }
        prefix.push('/');
    }
    Ok(())
}

/// Every ref whose name starts with `prefix` (`refs/heads/`, `refs/`), sorted by name.
/// Packed refs with no loose file are listed too; a loose ref wins over its packed self.
pub fn list(repo: &Repo, prefix: &str) -> R<Vec<RefInfo>> {
    let mut found = Vec::new();
    let dir_part = prefix.rsplit_once('/').map(|(d, _)| d).unwrap_or("");
    let root = repo.common_dir.join(dir_part);
    collect(repo, &root, dir_part, &mut found)?;
    for (name, oid) in packed(repo)? {
        if name.starts_with(prefix) && !found.iter().any(|r| r.name == name) {
            found.push(RefInfo {
                name,
                oid,
                symref: None,
            });
        }
    }
    found.retain(|r| r.name.starts_with(prefix));
    found.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(found)
}

/// Write every ref under `refs/` into `packed-refs` and remove the loose files, as
/// `pack-refs --all` does. Symbolic refs stay loose (a packed entry cannot be one).
pub fn pack_all(repo: &Repo) -> R<()> {
    let all = list(repo, "refs/")?;
    let mut text = "# pack-refs with: peeled fully-peeled sorted \n".to_string();
    let mut packed_names = Vec::new();
    for info in &all {
        if info.symref.is_some() {
            continue;
        }
        text.push_str(&format!("{} {}\n", info.oid, info.name));
        packed_names.push(info.name.clone());
    }
    write_atomically(&repo.common_dir.join("packed-refs"), text.as_bytes())?;
    for name in &packed_names {
        let path = path_of(repo, name);
        if path.is_file() {
            fs::remove_file(&path)?;
        }
        // Prune the directories the loose file emptied, up to `refs/`.
        let stop = repo.common_dir.join("refs");
        let mut dir = path.parent().map(Path::to_path_buf);
        while let Some(d) = dir {
            if d == stop || fs::remove_dir(&d).is_err() {
                break;
            }
            dir = d.parent().map(Path::to_path_buf);
        }
    }
    Ok(())
}

fn collect(repo: &Repo, dir: &Path, name: &str, out: &mut Vec<RefInfo>) -> R<()> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Ok(());
    };
    for entry in entries {
        let entry = entry?;
        let file_name = entry.file_name().to_string_lossy().to_string();
        let full = if name.is_empty() {
            file_name.clone()
        } else {
            format!("{name}/{file_name}")
        };
        if entry.path().is_dir() {
            collect(repo, &entry.path(), &full, out)?;
        } else if !file_name.ends_with(".lock") && full.starts_with("refs/") {
            let symref = match read_raw(repo, &full)? {
                Some(RefValue::Symbolic(t)) => Some(t),
                _ => None,
            };
            if let Some(oid) = resolve(repo, &full)? {
                out.push(RefInfo {
                    name: full,
                    oid,
                    symref,
                });
            }
        }
    }
    Ok(())
}

/// git's `check-ref-format` rules for a full ref name.
pub fn is_valid_ref_name(name: &str) -> bool {
    if name.is_empty()
        || name.starts_with('/')
        || name.ends_with('/')
        || name.ends_with('.')
        || name.contains("..")
        || name.contains("//")
        || name.contains("@{")
        || name == "@"
        || name
            .chars()
            .any(|c| c.is_control() || matches!(c, ' ' | '~' | '^' | ':' | '?' | '*' | '[' | '\\'))
    {
        return false;
    }
    name.split('/')
        .all(|part| !part.starts_with('.') && !part.ends_with(".lock"))
}

/// A branch name is valid when `refs/heads/<name>` is, and it is not `-…` or `HEAD`.
pub fn is_valid_branch_name(name: &str) -> bool {
    !name.starts_with('-') && name != "HEAD" && is_valid_ref_name(&format!("refs/heads/{name}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn branch_names_follow_check_ref_format() {
        // Given
        let good = ["main", "feature/oauth", "a.b", "v1.0"];
        let bad = [
            "x y", "a..b", "a/", "/a", "a.lock", ".hidden", "a@{b", "HEAD", "-x", "a:b",
        ];
        // When / Then
        assert!(good.iter().all(|n| is_valid_branch_name(n)), "{good:?}");
        assert!(bad.iter().all(|n| !is_valid_branch_name(n)), "{bad:?}");
    }
}
