//! `git clean [-f] [-d] [-x] [-n] [-q] [--] [<pathspec>…]`

use std::fs;

use crate::args::{unsupported, Args, Tok};
use crate::cx::Cx;
use crate::fail::{Fail, R};
use crate::ignore::Ignore;
use crate::index;
use crate::paths::{relative_to, slash};
use crate::pathspec::Pathspec;
use crate::repo::Repo;
use crate::workdir;

pub fn run(cx: &Cx, args: &[String]) -> R<()> {
    let (mut force, mut dirs, mut ignored, mut dry, mut quiet) = (0, false, false, false, false);
    let mut specs: Vec<String> = Vec::new();
    let mut a = Args::new(args);
    while let Some(tok) = a.next() {
        match tok {
            Tok::Short('f') | Tok::Long("force", None) => force += 1,
            Tok::Short('d') => dirs = true,
            Tok::Short('x') => ignored = true,
            Tok::Short('n') | Tok::Long("dry-run", None) => dry = true,
            Tok::Short('q') | Tok::Long("quiet", None) => quiet = true,
            Tok::DashDash => {}
            Tok::Pos(p) => specs.push(p.to_string()),
            other => return Err(unsupported("clean", other)),
        }
    }
    let repo = Repo::discover(cx)?;
    let work_tree = repo.work_tree()?.to_path_buf();
    if force > 1 {
        return Err(Fail::refuse(
            "`clean -ff` (removing nested repositories) is not in the contract",
        ));
    }
    let require_force = repo.config.bool("clean.requireforce").unwrap_or(true);
    if require_force && force == 0 && !dry {
        return Err(Fail::fatal("clean.requireForce defaults to true and neither -i, -n, nor -f given; refusing to clean"));
    }
    let pathspec = Pathspec::parse(&repo, &specs)?;
    let idx = index::load(&repo)?;
    let ignore = Ignore::new(&repo);
    let found = workdir::untracked(&repo, &idx, (!ignored).then_some(&ignore), false)?;
    for entry in found {
        let is_dir = entry.ends_with('/');
        let rel = entry.trim_end_matches('/');
        if !pathspec.matches(rel) || (is_dir && !dirs) {
            continue;
        }
        let shown = shown_path(&repo, &work_tree, &entry);
        let abs = work_tree.join(rel);
        if is_dir && workdir::is_nested_repo(&abs) {
            cx.out(&format!("Skipping repository {shown}\n"));
            continue;
        }
        if !quiet || dry {
            let verb = if dry { "Would remove" } else { "Removing" };
            if !quiet {
                cx.out(&format!("{verb} {shown}\n"));
            }
        }
        if !dry {
            remove(&abs, is_dir)?;
        }
    }
    Ok(())
}

fn shown_path(repo: &Repo, work_tree: &std::path::Path, entry: &str) -> String {
    let rel = relative_to(&work_tree.join(entry.trim_end_matches('/')), &repo.cwd);
    let text = slash(&rel);
    if entry.ends_with('/') {
        format!("{text}/")
    } else {
        text
    }
}

/// Remove a file or a directory tree, keeping any nested repository inside.
fn remove(path: &std::path::Path, is_dir: bool) -> R<()> {
    if !is_dir {
        fs::remove_file(path)?;
        return Ok(());
    }
    for entry in fs::read_dir(path)? {
        let child = entry?.path();
        let child_is_dir = fs::symlink_metadata(&child)?.is_dir();
        if child_is_dir && workdir::is_nested_repo(&child) {
            continue;
        }
        remove(&child, child_is_dir)?;
    }
    let _ = fs::remove_dir(path);
    Ok(())
}
