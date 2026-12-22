//! `git cat-file (-t | -s | -p | -e) <object>` and `git cat-file <type> <object>`

use crate::args::{unsupported, Args, Tok};
use crate::cx::Cx;
use crate::fail::{Fail, R};
use crate::oid::Oid;
use crate::repo::Repo;
use crate::revparse::{peel, resolve};
use crate::store::{Kind, Object};
use crate::tree::parse_tree;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Type,
    Size,
    Pretty,
    Exists,
}

pub fn run(cx: &Cx, args: &[String]) -> R<()> {
    let mut mode: Option<Mode> = None;
    let mut positional: Vec<&str> = Vec::new();
    let mut a = Args::new(args);
    while let Some(tok) = a.next() {
        match tok {
            Tok::Short('t') => mode = Some(Mode::Type),
            Tok::Short('s') => mode = Some(Mode::Size),
            Tok::Short('p') => mode = Some(Mode::Pretty),
            Tok::Short('e') => mode = Some(Mode::Exists),
            Tok::Pos(p) => positional.push(p),
            other => return Err(unsupported("cat-file", other)),
        }
    }
    let repo = Repo::discover(cx)?;
    match (mode, positional.as_slice()) {
        (Some(mode), [name]) => by_mode(cx, &repo, mode, name),
        (None, [kind, name]) => raw(cx, &repo, kind, name),
        _ => Err(Fail::Usage(
            "usage: git cat-file (-t | -s | -p | -e) <object> | <type> <object>".into(),
        )),
    }
}

fn find(repo: &Repo, name: &str) -> R<(Oid, Object)> {
    let oid = resolve(repo, name)?
        .ok_or_else(|| Fail::fatal(format!("Not a valid object name {name}")))?;
    let object = repo
        .store
        .read(&oid)?
        .ok_or_else(|| Fail::fatal(format!("Not a valid object name {name}")))?;
    Ok((oid, object))
}

fn by_mode(cx: &Cx, repo: &Repo, mode: Mode, name: &str) -> R<()> {
    let (_, object) = find(repo, name)?;
    match mode {
        Mode::Exists => {}
        Mode::Type => cx.out(&format!("{}\n", object.kind.name())),
        Mode::Size => cx.out(&format!("{}\n", object.body.len())),
        Mode::Pretty if object.kind == Kind::Tree => {
            for entry in parse_tree(&object.body)? {
                cx.out(&format!(
                    "{:06o} {} {}\t{}\n",
                    entry.mode,
                    entry.type_name(),
                    entry.oid,
                    entry.name
                ));
            }
        }
        Mode::Pretty => cx.out_bytes(&object.body),
    }
    Ok(())
}

fn raw(cx: &Cx, repo: &Repo, kind: &str, name: &str) -> R<()> {
    let (oid, _) = find(repo, name)?;
    if Kind::parse(kind).is_none() {
        return Err(Fail::fatal(format!("invalid object type \"{kind}\"")));
    }
    let peeled = peel(repo, &oid, kind)?
        .ok_or_else(|| Fail::fatal(format!("git cat-file {name}: bad file")))?;
    cx.out_bytes(&repo.store.get(&peeled)?.body);
    Ok(())
}
