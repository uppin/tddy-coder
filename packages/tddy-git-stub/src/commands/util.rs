//! Helpers several subcommands share.

use std::fs;

use crate::fail::{Fail, R};
use crate::head::{self, Head};
use crate::oid::Oid;
use crate::refs;
use crate::repo::Repo;

/// Refuse when one of the hooks `names` is installed: the stub never runs a program, so a hook
/// would silently not run.
pub fn refuse_if_hooks(repo: &Repo, names: &[&str]) -> R<()> {
    if let Some(path) = repo.config.string("core.hookspath") {
        return Err(Fail::refuse(format!(
            "core.hooksPath ({path}) is set and the stub does not run hooks"
        )));
    }
    for name in names {
        if fs::metadata(repo.common_dir.join("hooks").join(name)).is_ok() {
            return Err(Fail::refuse(format!(
                "the `{name}` hook is installed and the stub does not run hooks"
            )));
        }
    }
    Ok(())
}

/// Move what HEAD points at (its branch, or HEAD itself when detached) to `oid`.
pub fn advance_head(repo: &Repo, oid: &Oid) -> R<()> {
    match head::read(repo)? {
        Head::Branch { name, .. } => refs::write_direct(repo, &name, oid),
        Head::Detached(_) => head::detach(repo, oid),
    }
}

/// `abbrev subject` of a commit, as `HEAD is now at …` shows it.
pub fn describe_commit(repo: &Repo, oid: &Oid) -> R<String> {
    let commit = crate::commit::read_commit(&repo.store, oid)?;
    Ok(format!(
        "{} {}",
        repo.store.abbreviate(oid, 7)?,
        commit.subject()
    ))
}
