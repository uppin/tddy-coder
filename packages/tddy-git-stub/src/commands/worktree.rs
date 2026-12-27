//! `git worktree add | list | remove | prune`

use std::fs;
use std::path::{Path, PathBuf};

use crate::args::{unsupported, Args, Tok};
use crate::checkout::switch_tree;
use crate::config::{ConfigFile, Key};
use crate::cx::Cx;
use crate::fail::{Fail, R};
use crate::fsutil;
use crate::head::{self, Head};
use crate::index;
use crate::oid::Oid;
use crate::paths::normalize;
use crate::refs::{self, is_valid_branch_name};
use crate::repo::Repo;
use crate::revparse::resolve_commit;
use crate::status::{self, Untracked};
use crate::store::write_atomically;
use crate::tree::Flat;
use crate::worktrees::{self, Worktree};

use super::util::{describe_commit, refuse_if_hooks};

pub fn run(cx: &Cx, args: &[String]) -> R<()> {
    let Some((sub, rest)) = args.split_first() else {
        return Err(Fail::Usage(
            "subcommand required: add, list, remove or prune".into(),
        ));
    };
    match sub.as_str() {
        "add" => add(cx, rest),
        "list" => list(cx, rest),
        "remove" => remove(cx, rest),
        "prune" => prune(cx, rest),
        other => Err(Fail::refuse(format!(
            "`git worktree {other}` is not in the contract"
        ))),
    }
}

enum Checkout {
    NewBranch { name: String, start: Oid },
    Branch(String),
    Detached(Oid),
}

fn add(cx: &Cx, args: &[String]) -> R<()> {
    let (mut quiet, mut force, mut detach) = (false, false, false);
    let mut branch: Option<String> = None;
    let mut positional: Vec<&str> = Vec::new();
    let mut a = Args::new(args);
    while let Some(tok) = a.next() {
        match tok {
            Tok::Short('q') | Tok::Long("quiet", None) => quiet = true,
            Tok::Short('f') | Tok::Long("force", None) => force = true,
            Tok::Long("detach", None) => detach = true,
            Tok::Short('b') => branch = Some(a.short_value('b')?.to_string()),
            Tok::Long("checkout", None) => {}
            Tok::Pos(p) => positional.push(p),
            other => return Err(unsupported("worktree add", other)),
        }
    }
    let repo = Repo::discover(cx)?;
    let (path_arg, commitish) = match positional.as_slice() {
        [path] => (*path, None),
        [path, commitish] => (*path, Some(*commitish)),
        _ => {
            return Err(Fail::Usage(
                "usage: git worktree add [<options>] <path> [<commit-ish>]".into(),
            ))
        }
    };
    refuse_if_hooks(&repo, &["post-checkout"])?;
    let path = normalize(&cx.absolute(path_arg));
    let (plan, preparing) = decide(&repo, &path, commitish, branch, detach, force)?;
    // git creates the new branch (a `git branch` of its own) before it validates the path.
    if let Checkout::NewBranch { name, start } = &plan {
        refs::write_direct(&repo, &format!("refs/heads/{name}"), start)?;
        let tracked = match commitish {
            Some(spec) => super::branch::track_remote_start(&repo, name, spec)?,
            None => None,
        };
        if let (Some(upstream), false) = (tracked, quiet) {
            cx.out(&format!("branch '{name}' set up to track '{upstream}'.\n"));
        }
    }
    if path.exists() && (!path.is_dir() || fs::read_dir(&path)?.next().is_some()) {
        return Err(Fail::fatal(format!("'{}' already exists", path.display())));
    }
    fs::create_dir_all(&path)?;
    let path = path.canonicalize()?;
    let admin = admin_dir(&repo, &path)?;
    if !quiet {
        cx.err(&format!(
            "Preparing worktree ({})\n",
            preparing_text(&repo, &plan, &preparing)?
        ));
    }
    create(cx, &repo, &path, &admin, &plan, quiet)
}

fn decide(
    repo: &Repo,
    path: &Path,
    commitish: Option<&str>,
    branch: Option<String>,
    detach: bool,
    force: bool,
) -> R<(Checkout, String)> {
    let commit = |spec: &str| -> R<Oid> {
        resolve_commit(repo, spec)?.ok_or_else(|| Fail::fatal(format!("invalid reference: {spec}")))
    };
    let start_or_head = |spec: Option<&str>| -> R<Oid> {
        match spec {
            Some(s) => commit(s),
            None => head::read(repo)?
                .oid()
                .ok_or_else(|| Fail::fatal("invalid reference: HEAD")),
        }
    };
    let existing_branch = |name: &str| -> R<Checkout> {
        let full = format!("refs/heads/{name}");
        if !force {
            if let Some(other) = worktrees::checked_out_anywhere(repo, &full)? {
                return Err(Fail::fatal(format!(
                    "'{name}' is already used by worktree at '{}'",
                    other.display()
                )));
            }
        }
        Ok(Checkout::Branch(name.to_string()))
    };
    if let Some(name) = branch {
        if !is_valid_branch_name(&name) {
            return Err(Fail::fatal(format!("'{name}' is not a valid branch name")));
        }
        if refs::resolve(repo, &format!("refs/heads/{name}"))?.is_some() {
            return Err(Fail::Raw(
                255,
                format!("fatal: a branch named '{name}' already exists\n"),
            ));
        }
        let start = start_or_head(commitish)?;
        return Ok((Checkout::NewBranch { name, start }, "new".into()));
    }
    if detach {
        return Ok((
            Checkout::Detached(start_or_head(commitish)?),
            "detached".into(),
        ));
    }
    match commitish {
        Some(spec) if refs::resolve(repo, &format!("refs/heads/{spec}"))?.is_some() => {
            Ok((existing_branch(spec)?, "checking out".into()))
        }
        Some(spec) => {
            if let Some((remote, start)) = dwim_remote_tracking(repo, spec)? {
                let mut file = ConfigFile::load(&repo.common_dir.join("config"))?;
                file.set(
                    &Key::parse(&format!("branch.{spec}.remote")).unwrap(),
                    &remote,
                )?;
                file.set(
                    &Key::parse(&format!("branch.{spec}.merge")).unwrap(),
                    &format!("refs/heads/{spec}"),
                )?;
                file.save()?;
                return Ok((
                    Checkout::NewBranch {
                        name: spec.to_string(),
                        start,
                    },
                    "new".into(),
                ));
            }
            Ok((Checkout::Detached(commit(spec)?), "detached".into()))
        }
        None => {
            let name = path
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .ok_or_else(|| Fail::fatal("invalid path"))?;
            if refs::resolve(repo, &format!("refs/heads/{name}"))?.is_some() {
                return Ok((existing_branch(&name)?, "checking out".into()));
            }
            let start = start_or_head(None)?;
            Ok((Checkout::NewBranch { name, start }, "new".into()))
        }
    }
}

/// The remote-tracking branch a bare branch name abbreviates, when exactly one
/// remote carries it — the `git checkout <branch>` DWIM that `worktree add` shares.
fn dwim_remote_tracking(repo: &Repo, spec: &str) -> R<Option<(String, Oid)>> {
    if spec.starts_with("refs/") || spec == "HEAD" || spec.starts_with('-') {
        return Ok(None);
    }
    if !is_valid_branch_name(spec) {
        return Ok(None);
    }
    let mut found = Vec::new();
    for r in refs::list(repo, "refs/remotes/")? {
        if let Some(rest) = r.name.strip_prefix("refs/remotes/") {
            if let Some((remote, branch)) = rest.split_once('/') {
                if branch == spec {
                    found.push((remote.to_string(), r.oid));
                }
            }
        }
    }
    match found.len() {
        0 => Ok(None),
        1 => Ok(Some(found.into_iter().next().expect("exactly one"))),
        _ => Err(Fail::fatal(format!(
            "multiple remote-tracking branches match '{spec}'"
        ))),
    }
}

fn preparing_text(repo: &Repo, plan: &Checkout, _how: &str) -> R<String> {
    Ok(match plan {
        Checkout::NewBranch { name, .. } => format!("new branch '{name}'"),
        Checkout::Branch(name) => format!("checking out '{name}'"),
        Checkout::Detached(oid) => format!("detached HEAD {}", repo.store.abbreviate(oid, 7)?),
    })
}

/// A fresh administrative directory name under `<common>/worktrees/`, numbered when taken.
fn admin_dir(repo: &Repo, path: &Path) -> R<PathBuf> {
    let base = path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .ok_or_else(|| Fail::fatal("invalid path"))?;
    let parent = repo.common_dir.join("worktrees");
    let mut name = base.clone();
    let mut n = 0;
    while parent.join(&name).exists() {
        n += 1;
        name = format!("{base}{n}");
    }
    Ok(parent.join(name))
}

fn create(cx: &Cx, repo: &Repo, path: &Path, admin: &Path, plan: &Checkout, quiet: bool) -> R<()> {
    let (head_text, commit) = match plan {
        Checkout::NewBranch { name, start } => (format!("ref: refs/heads/{name}\n"), *start),
        Checkout::Branch(name) => {
            let tip = refs::resolve(repo, &format!("refs/heads/{name}"))?
                .ok_or_else(|| Fail::fatal(format!("invalid reference: {name}")))?;
            (format!("ref: refs/heads/{name}\n"), tip)
        }
        Checkout::Detached(oid) => (format!("{oid}\n"), *oid),
    };
    write_atomically(&admin.join("HEAD"), head_text.as_bytes())?;
    write_atomically(&admin.join("commondir"), b"../..\n")?;
    write_atomically(
        &admin.join("gitdir"),
        format!("{}\n", path.join(".git").display()).as_bytes(),
    )?;
    write_atomically(
        &path.join(".git"),
        format!("gitdir: {}\n", admin.display()).as_bytes(),
    )?;
    let linked = Repo::open(
        cx_for(cx, path),
        admin.to_path_buf(),
        Some(path.to_path_buf()),
    )?;
    let mut idx = Flat::new();
    let new_flat = head::commit_flat(&linked, &commit)?;
    switch_tree(&linked, &Flat::new(), &new_flat, &mut idx, true)?;
    index::save(&linked, &idx)?;
    if !quiet {
        cx.out(&format!(
            "HEAD is now at {}\n",
            describe_commit(&linked, &commit)?
        ));
    }
    Ok(())
}

fn cx_for<'a>(cx: &'a Cx, _path: &Path) -> &'a Cx<'a> {
    cx
}

fn list(cx: &Cx, args: &[String]) -> R<()> {
    let mut porcelain = false;
    let mut a = Args::new(args);
    while let Some(tok) = a.next() {
        match tok {
            Tok::Long("porcelain", None) => porcelain = true,
            other => return Err(unsupported("worktree list", other)),
        }
    }
    let repo = Repo::discover(cx)?;
    let all = worktrees::list(&repo)?;
    if porcelain {
        for wt in &all {
            cx.out(&porcelain_block(wt));
        }
        return Ok(());
    }
    let width = all
        .iter()
        .map(|w| w.path.display().to_string().chars().count())
        .max()
        .unwrap_or(0);
    for wt in &all {
        cx.out(&plain_line(&repo, wt, width)?);
    }
    Ok(())
}

fn porcelain_block(wt: &Worktree) -> String {
    let mut out = format!("worktree {}\n", wt.path.display());
    if wt.bare {
        out.push_str("bare\n");
    } else {
        match &wt.head {
            Head::Detached(oid) => out.push_str(&format!("HEAD {oid}\ndetached\n")),
            Head::Branch { name, oid } => out.push_str(&format!(
                "HEAD {}\nbranch {name}\n",
                oid.unwrap_or(Oid::NULL)
            )),
        }
    }
    if let Some(reason) = &wt.locked {
        out.push_str(&if reason.is_empty() {
            "locked\n".to_string()
        } else {
            format!("locked {reason}\n")
        });
    }
    if wt.prunable {
        out.push_str("prunable gitdir file points to non-existent location\n");
    }
    out.push('\n');
    out
}

fn plain_line(repo: &Repo, wt: &Worktree, width: usize) -> R<String> {
    let path = wt.path.display().to_string();
    let mut line = format!("{path:<width$}  ");
    if wt.bare {
        line.push_str("(bare)");
    } else {
        let abbrev = match wt.head.oid() {
            Some(oid) => repo.store.abbreviate(&oid, 7)?,
            None => "0000000".to_string(),
        };
        let place = match &wt.head {
            Head::Detached(_) => "(detached HEAD)".to_string(),
            Head::Branch { name, .. } => {
                format!("[{}]", name.strip_prefix("refs/heads/").unwrap_or(name))
            }
        };
        line.push_str(&format!("{abbrev} {place}"));
    }
    if wt.locked.is_some() {
        line.push_str(" locked");
    }
    if wt.prunable {
        line.push_str(" prunable");
    }
    line.push('\n');
    Ok(line)
}

fn remove(cx: &Cx, args: &[String]) -> R<()> {
    let mut force = 0;
    let mut positional: Vec<&str> = Vec::new();
    let mut a = Args::new(args);
    while let Some(tok) = a.next() {
        match tok {
            Tok::Short('f') | Tok::Long("force", None) => force += 1,
            Tok::Pos(p) => positional.push(p),
            other => return Err(unsupported("worktree remove", other)),
        }
    }
    let [arg] = positional.as_slice() else {
        return Err(Fail::Usage(
            "usage: git worktree remove [<options>] <worktree>".into(),
        ));
    };
    if force > 1 {
        return Err(Fail::refuse(
            "`worktree remove -f -f` (removing a locked worktree) is not in the contract",
        ));
    }
    let repo = Repo::discover(cx)?;
    let wanted = normalize(&cx.absolute(arg));
    let wanted = wanted.canonicalize().unwrap_or(wanted);
    let all = worktrees::list(&repo)?;
    let wt = all
        .iter()
        .find(|w| w.path.canonicalize().unwrap_or_else(|_| w.path.clone()) == wanted)
        .ok_or_else(|| Fail::fatal(format!("'{arg}' is not a working tree")))?;
    if wt.is_main {
        return Err(Fail::fatal(format!("'{arg}' is a main working tree")));
    }
    if let Some(reason) = &wt.locked {
        return Err(Fail::fatal(format!(
            "cannot remove a locked working tree, lock reason: {reason}\nuse 'remove -f -f' to override or unlock first"
        )));
    }
    if force == 0 && wt.path.exists() && is_dirty(cx, wt)? {
        return Err(Fail::fatal(format!(
            "'{arg}' contains modified or untracked files, use --force to delete it"
        )));
    }
    delete(wt)
}

/// Delete a worktree's checkout, then its registration.
fn delete(wt: &Worktree) -> R<()> {
    if wt.path.exists() {
        fs::remove_dir_all(&wt.path)?;
    }
    unregister(wt)
}

/// Delete a worktree's registration, `<common>/worktrees/<name>`.
fn unregister(wt: &Worktree) -> R<()> {
    // A registration that is already gone is removed: another git's `worktree prune`
    // drops it once the checkout is gone, and git's own remove goes on.
    fsutil::remove_dir(&wt.git_dir)
}

fn is_dirty(cx: &Cx, wt: &Worktree) -> R<bool> {
    let linked_cx = Cx {
        ctx: cx.ctx,
        globals: cx.globals,
        cwd: wt.path.clone(),
    };
    let repo = Repo::open(&linked_cx, wt.git_dir.clone(), Some(wt.path.clone()))?;
    let idx = index::load(&repo)?;
    let head = head::head_flat(&repo)?;
    let report = status::compute(&repo, &head, &idx, Untracked::Normal)?;
    Ok(!report.entries.is_empty() || !report.untracked.is_empty())
}

fn prune(cx: &Cx, args: &[String]) -> R<()> {
    let (mut dry_run, mut verbose) = (false, false);
    let mut a = Args::new(args);
    while let Some(tok) = a.next() {
        match tok {
            Tok::Short('n') | Tok::Long("dry-run", None) => dry_run = true,
            Tok::Short('v') | Tok::Long("verbose", None) => verbose = true,
            other => return Err(unsupported("worktree prune", other)),
        }
    }
    let repo = Repo::discover(cx)?;
    for wt in worktrees::list(&repo)? {
        if wt.is_main || !wt.prunable || wt.locked.is_some() {
            continue;
        }
        if verbose || dry_run {
            let name = wt
                .git_dir
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_default();
            cx.err(&format!(
                "Removing worktrees/{name}: gitdir file points to non-existent location\n"
            ));
        }
        if !dry_run {
            unregister(&wt)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A linked worktree as `worktrees::list` read it, its checkout and registration on disk.
    fn a_listed_worktree(root: &std::path::Path) -> Worktree {
        let wt = Worktree {
            path: root.join("checkout"),
            git_dir: root.join("main/.git/worktrees/checkout"),
            head: Head::Branch {
                name: "refs/heads/feature".to_string(),
                oid: None,
            },
            is_main: false,
            bare: false,
            locked: None,
            prunable: false,
        };
        fs::create_dir_all(&wt.path).unwrap();
        fs::create_dir_all(&wt.git_dir).unwrap();
        fs::write(wt.git_dir.join("HEAD"), "ref: refs/heads/feature\n").unwrap();
        wt
    }

    #[test]
    fn a_removal_whose_registration_another_git_pruned_meanwhile_succeeds() {
        // Given a worktree this git listed, whose registration another git's prune then dropped
        let root = tempfile::tempdir().unwrap();
        let wt = a_listed_worktree(root.path());
        fs::remove_dir_all(&wt.git_dir).unwrap();

        // When
        let removed = delete(&wt);

        // Then its checkout is gone too, and nothing failed
        assert!(removed.is_ok(), "{removed:?}");
        assert!(!wt.path.exists(), "the checkout was left behind");
    }

    #[test]
    fn a_prune_of_a_registration_another_git_dropped_meanwhile_succeeds() {
        // Given
        let root = tempfile::tempdir().unwrap();
        let wt = a_listed_worktree(root.path());
        fs::remove_dir_all(&wt.git_dir).unwrap();

        // When
        let pruned = unregister(&wt);

        // Then
        assert!(pruned.is_ok(), "{pruned:?}");
    }

    #[test]
    fn a_registration_that_cannot_be_deleted_fails_the_removal() {
        // Given a registration that is there but is no directory
        let root = tempfile::tempdir().unwrap();
        let wt = a_listed_worktree(root.path());
        fs::remove_dir_all(&wt.git_dir).unwrap();
        fs::write(&wt.git_dir, "not a directory").unwrap();

        // When
        let removed = delete(&wt);

        // Then
        assert!(
            removed.is_err(),
            "a registration left behind was not reported"
        );
    }
}
