//! The index stages of a conflicted merge, rebase or stash apply: stage 1 (base), 2 (ours),
//! 3 (theirs). The stub's index keeps stage 0 only, so the stages live in a sidecar of the
//! index file (`<index>.unmerged`, the same trick as the intent-to-add sidecar) and every
//! command that reports or resolves a conflict reads them from there.

use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

use crate::fail::{Fail, R};
use crate::oid::Oid;
use crate::repo::Repo;
use crate::store::write_atomically;
use crate::tree::Entry;

/// One conflicted path's three stages; any of them may be absent (add/add has no base,
/// modify/delete lacks the deleting side).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Stages {
    pub base: Option<Entry>,
    pub ours: Option<Entry>,
    pub theirs: Option<Entry>,
}

impl Stages {
    /// The two porcelain letters, from which stages survive: `U` updated, `A` added,
    /// `D` deleted, per side.
    pub fn code(&self) -> (char, char) {
        match (self.base, self.ours, self.theirs) {
            (Some(_), Some(_), Some(_)) => ('U', 'U'),
            (Some(_), Some(_), None) => ('U', 'D'),
            (Some(_), None, Some(_)) => ('D', 'U'),
            (Some(_), None, None) => ('D', 'D'),
            (None, Some(_), Some(_)) => ('A', 'A'),
            (None, Some(_), None) => ('A', 'U'),
            (None, None, Some(_)) => ('U', 'A'),
            (None, None, None) => (' ', ' '),
        }
    }

    /// The long-status wording for this stage combination.
    pub fn label(&self) -> &'static str {
        match (self.base, self.ours, self.theirs) {
            (Some(_), Some(_), Some(_)) => "both modified:",
            (Some(_), Some(_), None) => "deleted by them:",
            (Some(_), None, Some(_)) => "deleted by us:",
            (Some(_), None, None) => "both deleted:",
            (None, Some(_), Some(_)) => "both added:",
            (None, Some(_), None) => "added by us:",
            (None, None, Some(_)) => "added by them:",
            (None, None, None) => "both modified:",
        }
    }

    /// Each surviving stage as `(stage number, entry)`, in stage order.
    pub fn entries(&self) -> Vec<(u8, Entry)> {
        let mut out = Vec::new();
        if let Some(entry) = self.base {
            out.push((1, entry));
        }
        if let Some(entry) = self.ours {
            out.push((2, entry));
        }
        if let Some(entry) = self.theirs {
            out.push((3, entry));
        }
        out
    }

    pub fn stage(&self, number: u8) -> Option<Entry> {
        match number {
            1 => self.base,
            2 => self.ours,
            3 => self.theirs,
            _ => None,
        }
    }
}

/// Every conflicted path of this worktree, by path.
pub type Unmerged = BTreeMap<String, Stages>;

fn sidecar_path(repo: &Repo) -> PathBuf {
    let mut path = repo.index_path().into_os_string();
    path.push(".unmerged");
    path.into()
}

/// The conflicted paths recorded for this worktree; empty when no merge, rebase or stash
/// apply is stopped on a conflict.
pub fn load(repo: &Repo) -> R<Unmerged> {
    let text = match fs::read_to_string(sidecar_path(repo)) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Unmerged::new()),
        Err(e) => return Err(e.into()),
    };
    let mut out = Unmerged::new();
    for line in text.lines() {
        let mut parts = line.splitn(4, ' ');
        let stage: u8 = parts
            .next()
            .and_then(|s| s.parse().ok())
            .filter(|s| (1..=3).contains(s))
            .ok_or_else(|| Fail::fatal("unmerged sidecar corrupt"))?;
        let mode = parts
            .next()
            .and_then(|m| u32::from_str_radix(m, 8).ok())
            .ok_or_else(|| Fail::fatal("unmerged sidecar corrupt"))?;
        let oid = parts
            .next()
            .and_then(Oid::from_hex)
            .ok_or_else(|| Fail::fatal("unmerged sidecar corrupt"))?;
        let path = parts
            .next()
            .ok_or_else(|| Fail::fatal("unmerged sidecar corrupt"))?;
        let stages = out.entry(path.to_string()).or_default();
        match stage {
            1 => stages.base = Some(Entry { mode, oid }),
            2 => stages.ours = Some(Entry { mode, oid }),
            _ => stages.theirs = Some(Entry { mode, oid }),
        }
    }
    Ok(out)
}

/// Record `unmerged` as this worktree's conflicted paths; an empty map removes the sidecar.
pub fn save(repo: &Repo, unmerged: &Unmerged) -> R<()> {
    let path = sidecar_path(repo);
    if unmerged.is_empty() {
        return clear(repo);
    }
    let mut text = String::new();
    for (name, stages) in unmerged {
        if name.contains('\n') {
            return Err(Fail::refuse(format!(
                "path {name:?} contains a newline, which the unmerged sidecar cannot hold"
            )));
        }
        for (number, entry) in stages.entries() {
            text.push_str(&format!(
                "{number} {:06o} {} {name}\n",
                entry.mode, entry.oid
            ));
        }
    }
    write_atomically(&path, text.as_bytes())?;
    Ok(())
}

/// Forget every conflicted path (a merge finished or was aborted).
pub fn clear(repo: &Repo) -> R<()> {
    match fs::remove_file(sidecar_path(repo)) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e.into()),
    }
}
