//! `git reset [--soft|--mixed|--hard] [-q] [<commit>]` and `git reset [<commit>] [--] <paths>`

use crate::args::{unsupported, Args, Tok};
use crate::checkout::reset_hard;
use crate::cx::Cx;
use crate::fail::{Fail, R};
use crate::head;
use crate::index;
use crate::oid::Oid;
use crate::pathspec::Pathspec;
use crate::repo::Repo;
use crate::revparse::resolve_commit;
use crate::store::write_atomically;
use crate::tree::Flat;
use crate::workdir;

use super::util::{advance_head, describe_commit, refuse_if_hooks};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Soft,
    Mixed,
    Hard,
}

pub fn run(cx: &Cx, args: &[String]) -> R<()> {
    let (mut mode, mut quiet) = (None, false);
    let mut positional: Vec<String> = Vec::new();
    let mut paths: Option<Vec<String>> = None;
    let mut a = Args::new(args);
    while let Some(tok) = a.next() {
        match tok {
            Tok::Long("soft", None) => mode = Some(Mode::Soft),
            Tok::Long("mixed", None) => mode = Some(Mode::Mixed),
            Tok::Long("hard", None) => mode = Some(Mode::Hard),
            Tok::Short('q') | Tok::Long("quiet", None) => quiet = true,
            Tok::DashDash => paths = Some(Vec::new()),
            Tok::Pos(p) => match &mut paths {
                Some(list) => list.push(p.to_string()),
                None => positional.push(p.to_string()),
            },
            other => return Err(unsupported("reset", other)),
        }
    }
    let repo = Repo::discover(cx)?;
    repo.work_tree()?;
    let (rev, paths) = split_rev_and_paths(&repo, positional, paths)?;
    match paths {
        Some(paths) if !paths.is_empty() => {
            if matches!(mode, Some(Mode::Soft | Mode::Hard)) {
                let name = if mode == Some(Mode::Hard) {
                    "hard"
                } else {
                    "soft"
                };
                return Err(Fail::fatal(format!("Cannot do {name} reset with paths.")));
            }
            reset_paths(cx, &repo, rev.as_deref(), &paths, quiet)
        }
        _ => reset_commit(
            cx,
            &repo,
            mode.unwrap_or(Mode::Mixed),
            rev.as_deref(),
            quiet,
        ),
    }
}

/// Before any `--`, the first argument is a commit when it names one; the rest are paths.
fn split_rev_and_paths(
    repo: &Repo,
    mut positional: Vec<String>,
    after_dashdash: Option<Vec<String>>,
) -> R<(Option<String>, Option<Vec<String>>)> {
    if after_dashdash.is_some() {
        let rev = (!positional.is_empty()).then(|| positional.remove(0));
        return Ok((rev, after_dashdash));
    }
    let Some(first) = positional.first().cloned() else {
        return Ok((None, None));
    };
    if resolve_commit(repo, &first)?.is_some() {
        positional.remove(0);
        return Ok((Some(first), Some(positional)));
    }
    if repo.cwd.join(&first).exists() || head::read(repo)?.oid().is_none() {
        return Ok((None, Some(positional)));
    }
    Err(Fail::Raw(
        128,
        format!("fatal: ambiguous argument '{first}': unknown revision or path not in the working tree.\nUse '--' to separate paths from revisions, like this:\n'git <command> [<revision>...] -- [<file>...]'\n"),
    ))
}

fn target_flat(repo: &Repo, rev: Option<&str>) -> R<(Option<Oid>, Flat)> {
    let oid = match rev {
        Some(spec) => Some(resolve_commit(repo, spec)?.ok_or_else(|| {
            Fail::fatal(format!("Failed to resolve '{spec}' as a valid revision."))
        })?),
        None => head::read(repo)?.oid(),
    };
    let flat = match oid {
        Some(oid) => head::commit_flat(repo, &oid)?,
        None => Flat::new(),
    };
    Ok((oid, flat))
}

fn reset_paths(cx: &Cx, repo: &Repo, rev: Option<&str>, paths: &[String], quiet: bool) -> R<()> {
    let (_, source) = target_flat(repo, rev)?;
    let spec = Pathspec::parse(repo, paths)?;
    let mut idx = index::load(repo)?;
    let known: Vec<&str> = source
        .keys()
        .chain(idx.keys())
        .map(String::as_str)
        .collect();
    let touched: Vec<String> = known
        .iter()
        .filter(|p| spec.matches(p))
        .map(|p| p.to_string())
        .collect();
    for path in touched {
        match source.get(&path) {
            Some(entry) => idx.insert(path, *entry),
            None => idx.remove(&path),
        };
    }
    index::save(repo, &idx)?;
    if !quiet {
        cx.out(&unstaged_report(repo, &idx)?);
    }
    Ok(())
}

fn reset_commit(cx: &Cx, repo: &Repo, mode: Mode, rev: Option<&str>, quiet: bool) -> R<()> {
    refuse_if_hooks(repo, &["post-checkout"])?;
    let (target, new_flat) = target_flat(repo, rev)?;
    if target.is_none() && mode != Mode::Mixed {
        return Err(Fail::fatal("Failed to resolve 'HEAD' as a valid ref."));
    }
    let old = head::read(repo)?.oid();
    if let Some(old) = old {
        write_atomically(
            &repo.git_dir.join("ORIG_HEAD"),
            format!("{old}\n").as_bytes(),
        )?;
    }
    let mut idx = index::load(repo)?;
    if let Some(oid) = target {
        advance_head(repo, &oid)?;
    }
    match mode {
        Mode::Soft => return Ok(()),
        Mode::Mixed => idx = new_flat,
        Mode::Hard => reset_hard(repo, &new_flat, &mut idx)?,
    }
    index::save(repo, &idx)?;
    if quiet {
        return Ok(());
    }
    match (mode, target) {
        (Mode::Hard, Some(oid)) => cx.out(&format!(
            "HEAD is now at {}\n",
            describe_commit(repo, &oid)?
        )),
        (Mode::Mixed, _) => cx.out(&unstaged_report(repo, &idx)?),
        _ => {}
    }
    Ok(())
}

/// `Unstaged changes after reset:` and the `M`/`D` lines of what the work tree still differs by.
fn unstaged_report(repo: &Repo, idx: &Flat) -> R<String> {
    let mut lines = String::new();
    for (path, entry) in idx {
        match workdir::read_entry(repo, path)? {
            None => lines.push_str(&format!("D\t{path}\n")),
            Some(on_disk) if &on_disk != entry => lines.push_str(&format!("M\t{path}\n")),
            Some(_) => {}
        }
    }
    if lines.is_empty() {
        return Ok(lines);
    }
    Ok(format!("Unstaged changes after reset:\n{lines}"))
}
