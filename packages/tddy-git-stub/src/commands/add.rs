//! `git add [-A|--all] [-u|--update] [-f|--force] [-v] [--] [<pathspec>…]`

use std::collections::BTreeSet;

use crate::args::{unsupported, Args, Tok};
use crate::cx::Cx;
use crate::fail::{Fail, R};
use crate::ignore::Ignore;
use crate::index;
use crate::pathspec::Pathspec;
use crate::repo::Repo;
use crate::tree::Flat;
use crate::workdir;

pub fn run(cx: &Cx, args: &[String]) -> R<()> {
    let (mut all, mut update, mut force, mut verbose, mut intent) =
        (false, false, false, false, false);
    let mut specs: Vec<String> = Vec::new();
    let mut a = Args::new(args);
    while let Some(tok) = a.next() {
        match tok {
            Tok::Short('A') | Tok::Long("all", None) => all = true,
            Tok::Short('u') | Tok::Long("update", None) => update = true,
            Tok::Short('f') | Tok::Long("force", None) => force = true,
            Tok::Short('v') | Tok::Long("verbose", None) => verbose = true,
            Tok::Short('N') | Tok::Long("intent-to-add", None) => intent = true,
            Tok::DashDash => {}
            Tok::Pos(p) => specs.push(p.to_string()),
            other => return Err(unsupported("add", other)),
        }
    }
    let repo = Repo::discover(cx)?;
    repo.work_tree()?;
    if specs.is_empty() && !all && !update {
        cx.err("Nothing specified, nothing added.\nhint: Maybe you wanted to say 'git add .'?\nhint: Turn this message off by running\nhint: \"git config advice.addEmptyPathspec false\"\n");
        return Ok(());
    }
    let pathspec = Pathspec::parse(&repo, &specs)?;
    let mut idx = index::load(&repo)?;
    let mut touched = Vec::new();
    // Adding a conflicted path marks its resolution: the work-tree bytes (or the
    // deletion) become stage 0 and the stages go away, as with any other path here.
    let mut conflicts = crate::unmerged::load(&repo)?;
    if !conflicts.is_empty() {
        let resolved: Vec<String> = conflicts
            .keys()
            .filter(|path| pathspec.matches(path))
            .cloned()
            .collect();
        for path in resolved {
            match workdir::store_entry(&repo, &path)? {
                Some(entry) => {
                    idx.insert(path.clone(), entry);
                    touched.push(("add", path.clone()));
                }
                None => {
                    idx.remove(&path);
                    touched.push(("remove", path.clone()));
                }
            }
            conflicts.remove(&path);
        }
        crate::unmerged::save(&repo, &conflicts)?;
    }
    if intent {
        return intend(&repo, &pathspec, &specs, &idx, force);
    }
    refresh_tracked(&repo, &pathspec, &mut idx, &mut touched)?;
    let mut candidates: BTreeSet<String> = idx.keys().cloned().collect();
    if !update {
        let ignore = Ignore::new(&repo);
        let found = workdir::untracked(&repo, &idx, (!force).then_some(&ignore), true)?;
        let (wanted, ignored) = split_ignored(&repo, &pathspec, &specs, found, &ignore, force)?;
        report_ignored(&ignored)?;
        candidates.extend(wanted.iter().cloned());
        stage_untracked(&repo, &wanted, &mut idx, &mut touched)?;
    }
    check_matched(&repo, &pathspec, &candidates)?;
    index::save(&repo, &idx)?;
    if verbose {
        for (verb, path) in touched {
            cx.out(&format!("{verb} '{path}'\n"));
        }
    }
    Ok(())
}

/// Re-stage tracked files that changed and stage the removal of those that are gone.
fn refresh_tracked(
    repo: &Repo,
    pathspec: &Pathspec,
    idx: &mut Flat,
    touched: &mut Vec<(&'static str, String)>,
) -> R<()> {
    let paths: Vec<String> = idx
        .keys()
        .filter(|p| pathspec.matches(p))
        .cloned()
        .collect();
    for path in paths {
        match workdir::store_entry(repo, &path)? {
            None => {
                idx.remove(&path);
                touched.push(("remove", path));
            }
            Some(entry) if idx.get(&path) != Some(&entry) => {
                idx.insert(path.clone(), entry);
                touched.push(("add", path));
            }
            Some(_) => {}
        }
    }
    Ok(())
}

/// Untracked paths the user named that are ignored; everything else that matches is wanted.
fn split_ignored(
    repo: &Repo,
    pathspec: &Pathspec,
    specs: &[String],
    found: Vec<String>,
    ignore: &Ignore,
    force: bool,
) -> R<(Vec<String>, Vec<String>)> {
    let wanted: Vec<String> = found.into_iter().filter(|p| pathspec.matches(p)).collect();
    let mut ignored = Vec::new();
    if !force {
        for spec in specs {
            let rel = crate::paths::slash(
                crate::paths::normalize(&repo.cwd.join(spec))
                    .strip_prefix(repo.work_tree()?)
                    .unwrap_or(std::path::Path::new(spec)),
            );
            let on_disk = repo.work_tree()?.join(&rel);
            if on_disk.is_file() && ignore.is_ignored(&rel, false) && !wanted.contains(&rel) {
                ignored.push(rel);
            }
        }
    }
    Ok((wanted, ignored))
}

fn report_ignored(ignored: &[String]) -> R<()> {
    if ignored.is_empty() {
        return Ok(());
    }
    Err(Fail::Raw(
        1,
        format!(
            "The following paths are ignored by one of your .gitignore files:\n{}hint: Use -f if you really want to add them.\nhint: Turn this message off by running\nhint: \"git config advice.addIgnoredFile false\"\n",
            ignored.iter().map(|p| format!("{p}\n")).collect::<String>()
        ),
    ))
}

fn stage_untracked(
    repo: &Repo,
    wanted: &[String],
    idx: &mut Flat,
    touched: &mut Vec<(&'static str, String)>,
) -> R<()> {
    for path in wanted {
        if path.ends_with('/') {
            return Err(Fail::refuse(format!(
                "`{path}` is a nested repository; adding it as a gitlink is not in the contract (TODO(git-stub-local))"
            )));
        }
        if let Some(entry) = workdir::store_entry(repo, path)? {
            idx.insert(path.clone(), entry);
            touched.push(("add", path.clone()));
        }
    }
    Ok(())
}

/// A pathspec that selects no path and names nothing on disk is git's "did not match" error.
fn check_matched(repo: &Repo, pathspec: &Pathspec, candidates: &BTreeSet<String>) -> R<()> {
    let paths: Vec<&str> = candidates.iter().map(String::as_str).collect();
    for raw in pathspec.unmatched(&paths) {
        let exists = !raw.contains(['*', '?', '[']) && repo.cwd.join(raw).exists();
        if !exists {
            return Err(Fail::fatal(format!(
                "pathspec '{raw}' did not match any files"
            )));
        }
    }
    Ok(())
}

/// `git add -N`: record that the untracked files the pathspec names will be added later. Tracked
/// paths are left alone, as git leaves them.
fn intend(repo: &Repo, pathspec: &Pathspec, specs: &[String], idx: &Flat, force: bool) -> R<()> {
    let ignore = Ignore::new(repo);
    let found = workdir::untracked(repo, idx, (!force).then_some(&ignore), true)?;
    let (wanted, ignored) = split_ignored(repo, pathspec, specs, found, &ignore, force)?;
    report_ignored(&ignored)?;
    if let Some(dir) = wanted.iter().find(|p| p.ends_with('/')) {
        return Err(Fail::refuse(format!(
            "`{dir}` is a nested repository; adding it as a gitlink is not in the contract (TODO(git-stub-local))"
        )));
    }
    let mut candidates: BTreeSet<String> = idx.keys().cloned().collect();
    candidates.extend(wanted.iter().cloned());
    check_matched(repo, pathspec, &candidates)?;
    let mut waiting = index::load_intent(repo, idx)?;
    waiting.extend(wanted);
    index::save_intent(repo, &waiting)
}
