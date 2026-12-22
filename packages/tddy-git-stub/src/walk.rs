//! Walking history: which commits are reachable from some, but not from others, newest first.

use std::collections::{BinaryHeap, HashSet};

use crate::commit::{read_commit, Commit};
use crate::fail::R;
use crate::oid::Oid;
use crate::repo::Repo;

struct Queued {
    date: i64,
    /// Insertion order: among equal dates the one queued first comes out first, as in git.
    seq: u64,
    oid: Oid,
}

impl PartialEq for Queued {
    fn eq(&self, other: &Self) -> bool {
        self.date == other.date && self.seq == other.seq
    }
}
impl Eq for Queued {}
impl PartialOrd for Queued {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}
impl Ord for Queued {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.date
            .cmp(&other.date)
            .then_with(|| other.seq.cmp(&self.seq))
    }
}

/// Every ancestor of `tips` (themselves included).
pub fn ancestors(repo: &Repo, tips: &[Oid]) -> R<HashSet<Oid>> {
    let mut seen = HashSet::new();
    let mut stack: Vec<Oid> = tips.to_vec();
    while let Some(oid) = stack.pop() {
        if !seen.insert(oid) {
            continue;
        }
        stack.extend(read_commit(&repo.store, &oid)?.parents);
    }
    Ok(seen)
}

/// Whether `ancestor` is reachable from `descendant` (a commit is its own ancestor).
pub fn is_ancestor(repo: &Repo, ancestor: &Oid, descendant: &Oid) -> R<bool> {
    Ok(ancestors(repo, &[*descendant])?.contains(ancestor))
}

/// The commits reachable from `include` but not from `exclude`, newest committer date first.
pub fn walk(
    repo: &Repo,
    include: &[Oid],
    exclude: &[Oid],
    first_parent: bool,
) -> R<Vec<(Oid, Commit)>> {
    let hidden = ancestors(repo, exclude)?;
    let mut queue = BinaryHeap::new();
    let mut seen = HashSet::new();
    let mut seq = 0;
    let mut push = |queue: &mut BinaryHeap<Queued>, oid: Oid, date: i64| {
        queue.push(Queued { date, seq, oid });
        seq += 1;
    };
    for tip in include {
        if seen.insert(*tip) {
            push(
                &mut queue,
                *tip,
                read_commit(&repo.store, tip)?.committer.when.unix,
            );
        }
    }
    let mut out = Vec::new();
    while let Some(Queued { oid, .. }) = queue.pop() {
        if hidden.contains(&oid) {
            continue;
        }
        let commit = read_commit(&repo.store, &oid)?;
        let parents: Vec<Oid> = if first_parent {
            commit.parents.iter().take(1).copied().collect()
        } else {
            commit.parents.clone()
        };
        for parent in parents {
            if seen.insert(parent) {
                let date = read_commit(&repo.store, &parent)?.committer.when.unix;
                push(&mut queue, parent, date);
            }
        }
        out.push((oid, commit));
    }
    Ok(out)
}
