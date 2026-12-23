//! The index: the staged `path -> (mode, id)` map. It is the stub's own text format — one
//! `<octal mode> <id> <path>` line per entry — because nothing but the stub ever reads it.

use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;

use crate::fail::{Fail, R};
use crate::oid::Oid;
use crate::repo::Repo;
use crate::store::write_atomically;
use crate::tree::{Entry, Flat};

const HEADER: &str = "tddy-git-stub index 1";

/// Load this worktree's index (empty when there is none yet).
pub fn load(repo: &Repo) -> R<Flat> {
    let text = match fs::read_to_string(repo.index_path()) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Flat::new()),
        Err(e) => return Err(e.into()),
    };
    let corrupt = || Fail::fatal("index file corrupt");
    let mut lines = text.lines();
    if lines.next() != Some(HEADER) {
        return Err(corrupt());
    }
    let mut flat = Flat::new();
    for line in lines {
        let mut parts = line.splitn(3, ' ');
        let mode = parts
            .next()
            .and_then(|m| u32::from_str_radix(m, 8).ok())
            .ok_or_else(corrupt)?;
        let oid = parts.next().and_then(Oid::from_hex).ok_or_else(corrupt)?;
        let path = parts.next().ok_or_else(corrupt)?;
        flat.insert(path.to_string(), Entry { mode, oid });
    }
    Ok(flat)
}

pub fn save(repo: &Repo, index: &Flat) -> R<()> {
    let mut text = format!("{HEADER}\n");
    for (path, entry) in index {
        if path.contains('\n') {
            return Err(Fail::refuse(format!(
                "path {path:?} contains a newline, which the stub's index cannot hold"
            )));
        }
        text.push_str(&format!("{:o} {} {path}\n", entry.mode, entry.oid));
    }
    write_atomically(&repo.index_path(), text.as_bytes())?;
    Ok(())
}

/// Where this index records its intent-to-add paths (`git add -N`): a sidecar of one path per line,
/// next to whichever index file is in use. They are not staged — `commit` and `write-tree` never see
/// them — so they stay out of the staged map and `Flat` keeps meaning "what a commit would hold".
fn intent_path(repo: &Repo) -> PathBuf {
    let mut path = repo.index_path().into_os_string();
    path.push(".ita");
    path.into()
}

/// The paths added with `-N` that are still waiting: not staged since, and still on disk.
pub fn load_intent(repo: &Repo, staged: &Flat) -> R<BTreeSet<String>> {
    let text = match fs::read_to_string(intent_path(repo)) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(BTreeSet::new()),
        Err(e) => return Err(e.into()),
    };
    let work_tree = repo.work_tree()?;
    Ok(text
        .lines()
        .filter(|path| !staged.contains_key(*path) && work_tree.join(path).is_file())
        .map(str::to_string)
        .collect())
}

pub fn save_intent(repo: &Repo, paths: &BTreeSet<String>) -> R<()> {
    let text: String = paths.iter().map(|p| format!("{p}\n")).collect();
    write_atomically(&intent_path(repo), text.as_bytes())?;
    Ok(())
}

/// The staged entries plus the intent-to-add paths as empty blobs, which is how git lists them.
pub fn with_intent(repo: &Repo, staged: &Flat) -> R<Flat> {
    let mut all = staged.clone();
    let empty = Oid::of_object("blob", b"");
    for path in load_intent(repo, staged)? {
        all.insert(
            path,
            Entry {
                mode: 0o100644,
                oid: empty,
            },
        );
    }
    Ok(all)
}
