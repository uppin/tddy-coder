//! `git merge-base [--is-ancestor] …`: the best common ancestors of commits.

use std::collections::HashSet;

use crate::args::{unsupported, Args, Tok};
use crate::commit::read_commit;
use crate::cx::Cx;
use crate::fail::{Fail, R};
use crate::oid::Oid;
use crate::repo::Repo;
use crate::revparse::resolve_commit;
use crate::walk;

pub fn run(cx: &Cx, args: &[String]) -> R<()> {
    let mut is_ancestor = false;
    let mut revs: Vec<&str> = Vec::new();
    let mut a = Args::new(args);
    while let Some(tok) = a.next() {
        match tok {
            Tok::Long("is-ancestor", None) => is_ancestor = true,
            Tok::Pos(rev) => revs.push(rev),
            Tok::DashDash => revs.extend(a.rest()),
            other => return Err(unsupported("merge-base", other)),
        }
    }
    let repo = Repo::discover(cx)?;
    if is_ancestor {
        let [a, b] = revs.as_slice() else {
            return Err(Fail::Usage(
                "usage: git merge-base --is-ancestor <commit> <commit>".into(),
            ));
        };
        let (a, b) = (commit_of(&repo, a)?, commit_of(&repo, b)?);
        return Err(match walk::is_ancestor(&repo, &a, &b)? {
            true => Fail::Silent(0),
            false => Fail::Silent(1),
        });
    }
    if revs.len() < 2 {
        return Err(Fail::Usage(
            "usage: git merge-base <commit> <commit>...".into(),
        ));
    }
    let mut tips = Vec::new();
    for rev in &revs {
        tips.push(commit_of(&repo, rev)?);
    }
    match best_common(&repo, &tips)? {
        Some(oid) => {
            cx.out(&format!("{oid}\n"));
            Ok(())
        }
        None => Err(Fail::Silent(1)),
    }
}

fn commit_of(repo: &Repo, spec: &str) -> R<Oid> {
    resolve_commit(repo, spec)?
        .ok_or_else(|| Fail::fatal(format!("Not a valid object name {spec}")))
}

/// The common ancestors of `tips` that no other common ancestor reaches, newest first.
pub(crate) fn best_common_all(repo: &Repo, tips: &[Oid]) -> R<Vec<Oid>> {
    let mut common: Option<HashSet<Oid>> = None;
    for tip in tips {
        let ancestors = walk::ancestors(repo, &[*tip])?;
        common = Some(match common {
            None => ancestors,
            Some(had) => had.intersection(&ancestors).copied().collect(),
        });
    }
    let common = common.unwrap_or_default();
    let mut best: Vec<Oid> = Vec::new();
    for oid in &common {
        let dominated = common
            .iter()
            .any(|other| other != oid && walk::is_ancestor(repo, oid, other).unwrap_or(false));
        if !dominated {
            best.push(*oid);
        }
    }
    best.sort_by_key(|oid| {
        read_commit(&repo.store, oid)
            .map(|c| (c.committer.when.unix, oid.hex()))
            .unwrap_or_default()
    });
    best.reverse();
    Ok(best)
}

/// The newest best common ancestor of `tips`, if they share any history.
fn best_common(repo: &Repo, tips: &[Oid]) -> R<Option<Oid>> {
    Ok(best_common_all(repo, tips)?.into_iter().next())
}
