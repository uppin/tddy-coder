//! `git read-tree`: `-u --reset <tree-ish>` restores the working tree from a tree without
//! moving `HEAD`; the bare form sets the index to a tree and touches no file. Every other
//! `read-tree` form is refused.

use crate::args::{unsupported, Args, Tok};
use crate::checkout::reset_hard;
use crate::cx::Cx;
use crate::fail::{Fail, R};
use crate::index;
use crate::repo::Repo;
use crate::revparse::{peel, resolve};
use crate::tree;

pub fn run(cx: &Cx, args: &[String]) -> R<()> {
    let (mut update, mut reset, mut quiet) = (false, false, false);
    let mut positional: Vec<&str> = Vec::new();
    let mut a = Args::new(args);
    while let Some(tok) = a.next() {
        match tok {
            Tok::Short('u') => update = true,
            Tok::Long("reset", None) => reset = true,
            Tok::Short('q') | Tok::Long("quiet", None) => quiet = true,
            Tok::Pos(p) => positional.push(p),
            Tok::DashDash => positional.extend(a.rest()),
            other => return Err(unsupported("read-tree", other)),
        }
    }
    let _ = quiet;
    if update != reset {
        return Err(Fail::refuse(
            "only `git read-tree -u --reset <tree-ish>` and bare `git read-tree <tree-ish>` are in the contract",
        ));
    }
    let [spec] = positional.as_slice() else {
        return Err(Fail::Usage(
            "usage: git read-tree [-u --reset] <tree-ish>".into(),
        ));
    };
    let repo = Repo::discover(cx)?;
    repo.work_tree()?;
    let Some(oid) = resolve(&repo, spec)? else {
        return Err(Fail::fatal(format!("Not a valid object name {spec}")));
    };
    let Some(tree_oid) = peel(&repo, &oid, "tree")? else {
        return Err(Fail::fatal(format!("Not a valid object name {spec}")));
    };
    let new_flat = tree::flatten(&repo.store, &tree_oid)?;
    if !update {
        // Bare: the index becomes the tree; the working tree is left exactly as it is.
        index::save(&repo, &new_flat)?;
        return Ok(());
    }
    let mut idx = index::load(&repo)?;
    reset_hard(&repo, &new_flat, &mut idx)?;
    index::save(&repo, &idx)?;
    Ok(())
}
