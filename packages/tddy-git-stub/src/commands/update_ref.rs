//! `git update-ref [-m <reason>] [--no-deref] <ref> <new> [<old>]` and `-d <ref> [<old>]`

use crate::args::{unsupported, Args, Tok};
use crate::cx::Cx;
use crate::fail::{Fail, R};
use crate::oid::Oid;
use crate::refs::{self, is_valid_ref_name};
use crate::repo::Repo;
use crate::revparse::resolve;
use crate::store::Kind;

pub fn run(cx: &Cx, args: &[String]) -> R<()> {
    let (mut delete, mut no_deref) = (false, false);
    let mut positional: Vec<&str> = Vec::new();
    let mut a = Args::new(args);
    while let Some(tok) = a.next() {
        match tok {
            Tok::Short('d') => delete = true,
            Tok::Long("no-deref", None) => no_deref = true,
            Tok::Short('m') => {
                a.short_value('m')?;
            }
            Tok::Pos(p) => positional.push(p),
            other => return Err(unsupported("update-ref", other)),
        }
    }
    let repo = Repo::discover(cx)?;
    match (delete, positional.as_slice()) {
        (true, [name]) => remove(&repo, name, None, no_deref),
        (true, [name, old]) => remove(&repo, name, Some(old), no_deref),
        (false, [name, new]) => update(&repo, name, new, None, no_deref),
        (false, [name, new, old]) => update(&repo, name, new, Some(old), no_deref),
        _ => Err(Fail::Usage(
            "wrong number of arguments to `git update-ref`".into(),
        )),
    }
}

fn object_id(repo: &Repo, text: &str) -> R<Oid> {
    if Oid::from_hex(text) == Some(Oid::NULL) {
        return Ok(Oid::NULL);
    }
    resolve(repo, text)?.ok_or_else(|| Fail::fatal(format!("{text}: not a valid SHA1")))
}

fn target(repo: &Repo, name: &str, no_deref: bool) -> R<String> {
    if name != "HEAD" && !is_valid_ref_name(name) {
        return Err(Fail::fatal(format!("invalid ref format: {name}")));
    }
    if no_deref {
        Ok(name.to_string())
    } else {
        refs::final_name(repo, name)
    }
}

fn check_old(repo: &Repo, name: &str, old: Option<&str>) -> R<()> {
    let Some(old) = old else {
        return Ok(());
    };
    let expected = object_id(repo, old)?;
    let current = refs::resolve(repo, name)?;
    let matches = match current {
        Some(oid) => oid == expected,
        None => expected.is_null(),
    };
    if matches {
        return Ok(());
    }
    Err(Fail::fatal(match current {
        Some(oid) => format!("cannot lock ref '{name}': is at {oid} but expected {expected}"),
        None => format!("cannot lock ref '{name}': unable to resolve reference '{name}'"),
    }))
}

fn update(repo: &Repo, name: &str, new: &str, old: Option<&str>, no_deref: bool) -> R<()> {
    let real = target(repo, name, no_deref)?;
    let oid = object_id(repo, new)?;
    if oid.is_null() {
        check_old(repo, &real, old)?;
        refs::delete(repo, &real)?;
        return Ok(());
    }
    let kind = repo
        .store
        .read(&oid)?
        .ok_or_else(|| {
            Fail::fatal(format!(
                "{real}: trying to write ref '{real}' with nonexistent object {oid}"
            ))
        })?
        .kind;
    if real.starts_with("refs/heads/") && kind != Kind::Commit {
        return Err(Fail::fatal(format!(
            "{real}: trying to write non-commit object {oid} to branch '{real}'"
        )));
    }
    check_old(repo, &real, old)?;
    refs::write_direct(repo, &real, &oid)
}

fn remove(repo: &Repo, name: &str, old: Option<&str>, no_deref: bool) -> R<()> {
    let real = target(repo, name, no_deref)?;
    check_old(repo, &real, old)?;
    refs::delete(repo, &real)?;
    Ok(())
}
