//! What differs between HEAD, the index and the work tree — the data behind `status`, a refused
//! `commit`, `rm`'s safety check and `worktree remove`.

use std::collections::BTreeMap;

use crate::fail::R;
use crate::ignore::Ignore;
use crate::rename;
use crate::repo::Repo;
use crate::tree::{Entry, Flat, MODE_LINK};
use crate::workdir;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Delta {
    Added,
    Modified,
    Deleted,
    TypeChange,
    Renamed,
}

impl Delta {
    pub fn letter(self) -> char {
        match self {
            Delta::Added => 'A',
            Delta::Modified => 'M',
            Delta::Deleted => 'D',
            Delta::TypeChange => 'T',
            Delta::Renamed => 'R',
        }
    }
}

#[derive(Clone, Debug)]
pub struct StatusEntry {
    pub path: String,
    /// HEAD → index.
    pub staged: Option<Delta>,
    /// index → work tree.
    pub unstaged: Option<Delta>,
    /// The old path of a staged rename.
    pub from: Option<String>,
    /// The porcelain code of an unmerged path (`UU`, `DU`, …), when a merge, rebase or
    /// stash apply stopped on it.
    pub unmerged: Option<(char, char)>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Untracked {
    No,
    Normal,
    All,
}

pub struct Status {
    pub entries: Vec<StatusEntry>,
    pub untracked: Vec<String>,
}

fn change(before: &Entry, after: &Entry) -> Option<Delta> {
    if before == after {
        None
    } else if (before.mode == MODE_LINK) != (after.mode == MODE_LINK) {
        Some(Delta::TypeChange)
    } else {
        Some(Delta::Modified)
    }
}

pub fn compute(repo: &Repo, head: &Flat, index: &Flat, untracked: Untracked) -> R<Status> {
    let mut rows: BTreeMap<String, StatusEntry> = BTreeMap::new();
    staged_changes(repo, head, index, &mut rows)?;
    for (path, entry) in index {
        let unstaged = match workdir::read_entry(repo, path)? {
            None => Some(Delta::Deleted),
            Some(on_disk) => change(entry, &on_disk),
        };
        if unstaged.is_some() {
            rows.entry(path.clone())
                .or_insert_with(|| blank(path))
                .unstaged = unstaged;
        }
    }
    // `git add -N` paths are known to git: shown as added in the work tree, never as untracked.
    let known = crate::index::with_intent(repo, index)?;
    for path in known.keys().filter(|p| !index.contains_key(*p)) {
        rows.entry(path.clone())
            .or_insert_with(|| blank(path))
            .unstaged = Some(Delta::Added);
    }
    // A conflicted path reports its stage code, nothing else: it is neither staged,
    // unstaged nor untracked, whatever the stage-0 index says about it.
    let conflicts = crate::unmerged::load(repo)?;
    if !conflicts.is_empty() {
        for (path, stages) in &conflicts {
            let row = rows.entry(path.clone()).or_insert_with(|| blank(path));
            row.staged = None;
            row.unstaged = None;
            row.from = None;
            row.unmerged = Some(stages.code());
        }
    }
    let mut untracked = match untracked {
        Untracked::No => Vec::new(),
        mode => {
            let ignore = Ignore::new(repo);
            workdir::untracked(repo, &known, Some(&ignore), mode == Untracked::All)?
        }
    };
    if !conflicts.is_empty() {
        untracked.retain(|p| !conflicts.contains_key(p.trim_end_matches('/')));
    }
    Ok(Status {
        entries: rows.into_values().collect(),
        untracked,
    })
}

fn blank(path: &str) -> StatusEntry {
    StatusEntry {
        path: path.to_string(),
        staged: None,
        unstaged: None,
        from: None,
        unmerged: None,
    }
}

fn staged_changes(
    repo: &Repo,
    head: &Flat,
    index: &Flat,
    rows: &mut BTreeMap<String, StatusEntry>,
) -> R<()> {
    let mut removed = Vec::new();
    let mut added = Vec::new();
    for (path, entry) in index {
        match head.get(path) {
            None => added.push((path.clone(), *entry)),
            Some(before) => {
                if let Some(delta) = change(before, entry) {
                    rows.entry(path.clone())
                        .or_insert_with(|| blank(path))
                        .staged = Some(delta);
                }
            }
        }
    }
    for (path, entry) in head {
        if !index.contains_key(path) {
            removed.push((path.clone(), *entry));
        }
    }
    let pairs = rename::detect(repo, &removed, &added)?;
    for pair in &pairs {
        let row = rows
            .entry(pair.to.clone())
            .or_insert_with(|| blank(&pair.to));
        row.staged = Some(Delta::Renamed);
        row.from = Some(pair.from.clone());
    }
    for (path, _) in &added {
        if !pairs.iter().any(|p| &p.to == path) {
            rows.entry(path.clone())
                .or_insert_with(|| blank(path))
                .staged = Some(Delta::Added);
        }
    }
    for (path, _) in &removed {
        if !pairs.iter().any(|p| &p.from == path) {
            rows.entry(path.clone())
                .or_insert_with(|| blank(path))
                .staged = Some(Delta::Deleted);
        }
    }
    Ok(())
}
