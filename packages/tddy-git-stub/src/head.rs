//! `HEAD`: on a branch (born or unborn) or detached, and the tree it names.

use std::path::Path;

use crate::commit::read_commit;
use crate::fail::R;
use crate::oid::Oid;
use crate::refs::{self, RefValue};
use crate::repo::Repo;
use crate::tree::{flatten, Flat};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Head {
    /// On the branch `refs/heads/<name>`, which has a commit or not yet.
    Branch {
        name: String,
        oid: Option<Oid>,
    },
    Detached(Oid),
}

impl Head {
    pub fn oid(&self) -> Option<Oid> {
        match self {
            Head::Branch { oid, .. } => *oid,
            Head::Detached(oid) => Some(*oid),
        }
    }

    /// The branch's short name, when HEAD is on one.
    pub fn branch(&self) -> Option<&str> {
        match self {
            Head::Branch { name, .. } => name.strip_prefix("refs/heads/"),
            Head::Detached(_) => None,
        }
    }
}

/// `HEAD` as this worktree sees it.
pub fn read(repo: &Repo) -> R<Head> {
    read_at_dir(&repo.git_dir).and_then(|head| match head {
        Head::Branch { name, .. } => {
            let oid = refs::resolve(repo, &name)?;
            Ok(Head::Branch { name, oid })
        }
        detached => Ok(detached),
    })
}

/// The `HEAD` file in `git_dir` (another worktree's, say). A branch's commit is not looked up
/// here: use [`read`] for the current worktree, or [`with_oid`] for the rest.
pub fn read_at_dir(git_dir: &Path) -> R<Head> {
    Ok(match refs::read_raw_at(&git_dir.join("HEAD"))? {
        Some(RefValue::Symbolic(name)) => Head::Branch { name, oid: None },
        Some(RefValue::Direct(oid)) => Head::Detached(oid),
        None => Head::Branch {
            name: "refs/heads/master".to_string(),
            oid: None,
        },
    })
}

/// `head` with its branch's current commit filled in.
pub fn with_oid(repo: &Repo, head: Head) -> R<Head> {
    match head {
        Head::Branch { name, .. } => {
            let oid = refs::resolve(repo, &name)?;
            Ok(Head::Branch { name, oid })
        }
        detached => Ok(detached),
    }
}

/// The flat tree of a commit.
pub fn commit_flat(repo: &Repo, commit: &Oid) -> R<Flat> {
    flatten(&repo.store, &read_commit(&repo.store, commit)?.tree)
}

/// The flat tree HEAD holds; empty when unborn.
pub fn head_flat(repo: &Repo) -> R<Flat> {
    match read(repo)?.oid() {
        Some(oid) => commit_flat(repo, &oid),
        None => Ok(Flat::new()),
    }
}

/// Make HEAD point at the commit `oid` directly.
pub fn detach(repo: &Repo, oid: &Oid) -> R<()> {
    crate::store::write_atomically(&repo.git_dir.join("HEAD"), format!("{oid}\n").as_bytes())?;
    Ok(())
}
