//! `git write-tree` and `git commit-tree <tree> [-p <parent>]… [-m <msg>]…`

use crate::args::{unsupported, Args, Tok};
use crate::commit::{write_commit, Commit};
use crate::cx::Cx;
use crate::fail::{Fail, R};
use crate::ident::{self, Role};
use crate::index;
use crate::oid::Oid;
use crate::repo::Repo;
use crate::revparse::{peel, resolve};
use crate::tree::write_flat;

pub fn write_tree(cx: &Cx, args: &[String]) -> R<()> {
    let mut a = Args::new(args);
    if let Some(tok) = a.next() {
        return Err(unsupported("write-tree", tok));
    }
    let repo = Repo::discover(cx)?;
    let tree = write_flat(&repo.store, &index::load(&repo)?)?;
    cx.out(&format!("{tree}\n"));
    Ok(())
}

pub fn commit_tree(cx: &Cx, args: &[String]) -> R<()> {
    let mut parents: Vec<String> = Vec::new();
    let mut messages: Vec<String> = Vec::new();
    let mut tree_spec: Option<String> = None;
    let mut a = Args::new(args);
    while let Some(tok) = a.next() {
        match tok {
            Tok::Short('p') => parents.push(a.short_value('p')?.to_string()),
            Tok::Short('m') => messages.push(a.short_value('m')?.to_string()),
            Tok::Pos(p) if tree_spec.is_none() => tree_spec = Some(p.to_string()),
            other => return Err(unsupported("commit-tree", other)),
        }
    }
    let repo = Repo::discover(cx)?;
    let spec = tree_spec.ok_or_else(|| Fail::Usage("a tree is required".into()))?;
    let tree = object_of(&repo, &spec, "tree")?;
    let mut parent_ids = Vec::new();
    for parent in &parents {
        parent_ids.push(object_of(&repo, parent, "commit")?);
    }
    let message = if messages.is_empty() {
        String::from_utf8_lossy(&cx.stdin()).to_string()
    } else {
        let mut text = messages.join("\n\n");
        if !text.ends_with('\n') {
            text.push('\n');
        }
        text
    };
    let commit = Commit {
        tree,
        parents: parent_ids,
        author: ident::signature(cx, &repo.config, Role::Author)?,
        committer: ident::signature(cx, &repo.config, Role::Committer)?,
        message,
    };
    let oid = write_commit(&repo.store, &commit)?;
    cx.out(&format!("{oid}\n"));
    Ok(())
}

fn object_of(repo: &Repo, spec: &str, kind: &str) -> R<Oid> {
    let oid = resolve(repo, spec)?
        .ok_or_else(|| Fail::fatal(format!("Not a valid object name {spec}")))?;
    peel(repo, &oid, kind)?
        .ok_or_else(|| Fail::fatal(format!("{spec} is not a valid '{kind}' object")))
}
