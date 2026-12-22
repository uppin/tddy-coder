//! `git symbolic-ref [-q] [--short] [-m <reason>] <name> [<ref>]` and `-d <name>`

use crate::args::{unsupported, Args, Tok};
use crate::cx::Cx;
use crate::fail::{Fail, R};
use crate::refs::{self, is_valid_ref_name, RefValue};
use crate::repo::Repo;
use crate::revparse::shorten_ref;

pub fn run(cx: &Cx, args: &[String]) -> R<()> {
    let (mut quiet, mut short, mut delete) = (false, false, false);
    let mut positional: Vec<&str> = Vec::new();
    let mut a = Args::new(args);
    while let Some(tok) = a.next() {
        match tok {
            Tok::Short('q') | Tok::Long("quiet", None) => quiet = true,
            Tok::Long("short", None) => short = true,
            Tok::Short('d') | Tok::Long("delete", None) => delete = true,
            Tok::Short('m') => {
                a.short_value('m')?;
            }
            Tok::Pos(p) => positional.push(p),
            other => return Err(unsupported("symbolic-ref", other)),
        }
    }
    let repo = Repo::discover(cx)?;
    match (positional.as_slice(), delete) {
        ([name], true) => delete_symref(&repo, name),
        ([name], false) => read(cx, &repo, name, quiet, short),
        ([name, target], false) => set(&repo, name, target),
        _ => Err(Fail::Usage(
            "wrong number of arguments to `git symbolic-ref`".into(),
        )),
    }
}

fn read(cx: &Cx, repo: &Repo, name: &str, quiet: bool, short: bool) -> R<()> {
    match refs::read_raw(repo, name)? {
        Some(RefValue::Symbolic(target)) => {
            let shown = if short {
                shorten_ref(repo, &target)?
            } else {
                target
            };
            cx.out(&format!("{shown}\n"));
            Ok(())
        }
        Some(RefValue::Direct(_)) if quiet => Err(Fail::Silent(1)),
        Some(RefValue::Direct(_)) => Err(Fail::fatal(format!("ref {name} is not a symbolic ref"))),
        None if quiet => Err(Fail::Silent(1)),
        None => Err(Fail::fatal(format!("No such ref: {name}"))),
    }
}

fn set(repo: &Repo, name: &str, target: &str) -> R<()> {
    if !target.starts_with("refs/") {
        return Err(Fail::fatal(format!(
            "Refusing to point {name} outside of refs/"
        )));
    }
    if !is_valid_ref_name(target) {
        return Err(Fail::fatal(format!(
            "Refusing to set '{name}' to invalid ref '{target}'"
        )));
    }
    refs::write_symbolic(repo, name, target)
}

fn delete_symref(repo: &Repo, name: &str) -> R<()> {
    if name == "HEAD" {
        return Err(Fail::fatal("deleting 'HEAD' is not allowed"));
    }
    match refs::read_raw(repo, name)? {
        Some(RefValue::Symbolic(_)) => {
            refs::delete(repo, name)?;
            Ok(())
        }
        Some(RefValue::Direct(_)) => Err(Fail::fatal(format!(
            "Cannot delete {name}, not a symbolic ref"
        ))),
        None => Err(Fail::fatal(format!(
            "Cannot delete {name}, not a symbolic ref"
        ))),
    }
}
