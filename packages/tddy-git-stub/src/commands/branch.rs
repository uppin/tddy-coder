//! `git branch`: list, create, rename (`-m`/`-M`), delete (`-d`/`-D`), `--show-current`.

use crate::args::{unsupported, Args, Tok};
use crate::config::{ConfigFile, Key};
use crate::cx::Cx;
use crate::fail::{Fail, R};
use crate::head::{self, Head};
use crate::oid::Oid;
use crate::refformat::{self, RefContext, Row};
use crate::refs::{self, is_valid_branch_name, RefInfo};
use crate::repo::Repo;
use crate::revparse::resolve_commit;
use crate::walk::is_ancestor;
use crate::worktrees;

#[derive(Default)]
struct Options {
    show_current: bool,
    delete: bool,
    rename: bool,
    force: bool,
    list: bool,
    remotes: bool,
    all: bool,
    verbose: bool,
    quiet: bool,
    format: Option<String>,
    sort: Vec<String>,
    set_upstream_to: Option<String>,
    names: Vec<String>,
}

fn parse(args: &[String]) -> R<Options> {
    let mut o = Options::default();
    let mut a = Args::new(args);
    while let Some(tok) = a.next() {
        match tok {
            Tok::Long("show-current", None) => o.show_current = true,
            Tok::Short('d') | Tok::Long("delete", None) => o.delete = true,
            Tok::Short('D') => {
                o.delete = true;
                o.force = true;
            }
            Tok::Short('m') | Tok::Long("move", None) => o.rename = true,
            Tok::Short('M') => {
                o.rename = true;
                o.force = true;
            }
            Tok::Short('f') | Tok::Long("force", None) => o.force = true,
            Tok::Short('l') | Tok::Long("list", None) => o.list = true,
            Tok::Short('r') | Tok::Long("remotes", None) => o.remotes = true,
            Tok::Short('a') | Tok::Long("all", None) => o.all = true,
            Tok::Short('v') => o.verbose = true,
            Tok::Long("verbose", None) => o.verbose = true,
            Tok::Short('q') | Tok::Long("quiet", None) => o.quiet = true,
            Tok::Long("format", v) => o.format = Some(a.long_value("format", v)?.to_string()),
            Tok::Long("sort", v) => o.sort.push(a.long_value("sort", v)?.to_string()),
            Tok::Long("set-upstream-to", v) => {
                o.set_upstream_to = Some(a.long_value("set-upstream-to", v)?.to_string())
            }
            Tok::Pos(p) => o.names.push(p.to_string()),
            other => return Err(unsupported("branch", other)),
        }
    }
    Ok(o)
}

pub fn run(cx: &Cx, args: &[String]) -> R<()> {
    let o = parse(args)?;
    let repo = Repo::discover(cx)?;
    if let Some(upstream) = o.set_upstream_to.clone() {
        return set_upstream_to(cx, &repo, &upstream, &o.names);
    }
    if o.show_current {
        return show_current(cx, &repo);
    }
    if o.delete {
        return delete(cx, &repo, &o);
    }
    if o.rename {
        return rename(&repo, &o);
    }
    let listing =
        o.list || o.remotes || o.all || o.verbose || o.format.is_some() || o.names.is_empty();
    if listing {
        return list(cx, &repo, &o);
    }
    create(&repo, &o)
}

/// `git branch --set-upstream-to=<remote>/<branch> [<local>]`: point the local
/// branch at the remote-tracking branch, like `git push -u` does.
fn set_upstream_to(cx: &Cx, repo: &Repo, upstream: &str, names: &[String]) -> R<()> {
    let Some((remote, branch)) = upstream.split_once('/') else {
        return Err(Fail::fatal(format!(
            "cannot set upstream to '{upstream}': supply <remote>/<branch>"
        )));
    };
    if remote.is_empty() || !is_valid_branch_name(branch) {
        return Err(Fail::fatal(format!(
            "cannot set upstream to '{upstream}': supply <remote>/<branch>"
        )));
    }
    let local = match names {
        [] => head::read(repo)?
            .branch()
            .map(str::to_string)
            .ok_or_else(|| Fail::fatal("cannot set an upstream on a detached HEAD".to_string()))?,
        [one] => one.clone(),
        _ => {
            return Err(Fail::Usage(
                "usage: git branch --set-upstream-to=<remote>/<branch> [<branch>]".into(),
            ));
        }
    };
    if !is_valid_branch_name(&local) {
        return Err(Fail::fatal(format!("'{local}' is not a valid branch name")));
    }
    if refs::resolve(repo, &format!("refs/heads/{local}"))?.is_none() {
        return Err(Fail::fatal(format!("no such branch '{local}'")));
    }
    let mut file = ConfigFile::load(&repo.common_dir.join("config"))?;
    file.set(
        &Key::parse(&format!("branch.{local}.remote")).unwrap(),
        remote,
    )?;
    file.set(
        &Key::parse(&format!("branch.{local}.merge")).unwrap(),
        &format!("refs/heads/{branch}"),
    )?;
    file.save()?;
    cx.out(&format!(
        "Branch '{local}' set up to track remote branch '{remote}/{branch}' from '{remote}'.\n"
    ));
    Ok(())
}

/// git's default `branch.autoSetupMerge`: a branch created from a remote-tracking branch tracks it.
/// Records `branch.<name>.remote|merge` when `start` names `refs/remotes/<remote>/<branch>` (and no
/// local branch or tag of the same name wins the lookup) and returns `<remote>/<branch>`; any other
/// start point sets nothing.
pub fn track_remote_start(repo: &Repo, name: &str, start: &str) -> R<Option<String>> {
    if refs::resolve(repo, &format!("refs/heads/{start}"))?.is_some()
        || refs::resolve(repo, &format!("refs/tags/{start}"))?.is_some()
        || refs::resolve(repo, &format!("refs/remotes/{start}"))?.is_none()
    {
        return Ok(None);
    }
    let Some((remote, branch)) = start.split_once('/') else {
        return Ok(None);
    };
    let mut file = ConfigFile::load(&repo.common_dir.join("config"))?;
    file.set(
        &Key::parse(&format!("branch.{name}.remote")).unwrap(),
        remote,
    )?;
    file.set(
        &Key::parse(&format!("branch.{name}.merge")).unwrap(),
        &format!("refs/heads/{branch}"),
    )?;
    file.save()?;
    Ok(Some(start.to_string()))
}

fn show_current(cx: &Cx, repo: &Repo) -> R<()> {
    if let Some(name) = head::read(repo)?.branch() {
        cx.out(&format!("{name}\n"));
    }
    Ok(())
}

fn create(repo: &Repo, o: &Options) -> R<()> {
    let (name, start) = match o.names.as_slice() {
        [name] => (name, None),
        [name, start] => (name, Some(start.as_str())),
        _ => return Err(Fail::Usage("too many arguments to `git branch`".into())),
    };
    if !is_valid_branch_name(name) {
        return Err(Fail::fatal(format!("'{name}' is not a valid branch name")));
    }
    let full = format!("refs/heads/{name}");
    let exists = refs::resolve(repo, &full)?.is_some();
    if exists && !o.force {
        return Err(Fail::fatal(format!(
            "a branch named '{name}' already exists"
        )));
    }
    if exists {
        refuse_if_checked_out(repo, &full, name)?;
    }
    let tip = match start {
        Some(spec) => resolve_commit(repo, spec)?
            .ok_or_else(|| Fail::fatal(format!("not a valid object name: '{spec}'")))?,
        None => head::read(repo)?.oid().ok_or_else(|| {
            let current = head::read(repo)
                .ok()
                .and_then(|h| h.branch().map(str::to_string));
            Fail::fatal(format!(
                "not a valid object name: '{}'",
                current.unwrap_or_else(|| "HEAD".into())
            ))
        })?,
    };
    refs::write_direct(repo, &full, &tip)
}

fn refuse_if_checked_out(repo: &Repo, full: &str, name: &str) -> R<()> {
    match worktrees::checked_out_anywhere(repo, full)? {
        Some(path) => Err(Fail::fatal(format!(
            "cannot force update the branch '{name}' used by worktree at '{}'",
            path.display()
        ))),
        None => Ok(()),
    }
}

fn delete(cx: &Cx, repo: &Repo, o: &Options) -> R<()> {
    if o.remotes || o.all {
        return Err(Fail::refuse(
            "deleting remote-tracking branches is not in the contract",
        ));
    }
    let mut failed = false;
    for name in &o.names {
        match delete_one(cx, repo, name, o) {
            Ok(()) => {}
            Err(Fail::Error(_, message)) => {
                cx.err(&format!("error: {message}\n"));
                failed = true;
            }
            Err(Fail::Raw(_, text)) => {
                cx.err(&text);
                failed = true;
            }
            Err(other) => return Err(other),
        }
    }
    if failed {
        return Err(Fail::Silent(1));
    }
    Ok(())
}

fn delete_one(cx: &Cx, repo: &Repo, name: &str, o: &Options) -> R<()> {
    let full = format!("refs/heads/{name}");
    let Some(tip) = refs::resolve(repo, &full)? else {
        return Err(Fail::Error(1, format!("branch '{name}' not found")));
    };
    if let Some(path) = worktrees::checked_out_anywhere(repo, &full)? {
        return Err(Fail::Error(
            1,
            format!(
                "cannot delete branch '{name}' used by worktree at '{}'",
                path.display()
            ),
        ));
    }
    if !o.force {
        let merged = match head::read(repo)?.oid() {
            Some(head) => is_ancestor(repo, &tip, &head)?,
            None => false,
        };
        if !merged {
            return Err(Fail::Raw(
                1,
                format!("error: the branch '{name}' is not fully merged.\nIf you are sure you want to delete it, run 'git branch -D {name}'\n"),
            ));
        }
    }
    refs::delete(repo, &full)?;
    if !o.quiet {
        cx.out(&format!(
            "Deleted branch {name} (was {}).\n",
            repo.store.abbreviate(&tip, 7)?
        ));
    }
    Ok(())
}

fn rename(repo: &Repo, o: &Options) -> R<()> {
    let current = head::read(repo)?;
    let (old, new) = match o.names.as_slice() {
        [new] => match current.branch() {
            Some(old) => (old.to_string(), new.clone()),
            None => {
                return Err(Fail::fatal(
                    "cannot rename the current branch while not on any",
                ))
            }
        },
        [old, new] => (old.clone(), new.clone()),
        _ => {
            return Err(Fail::Usage(
                "wrong number of arguments to `git branch -m`".into(),
            ))
        }
    };
    if !is_valid_branch_name(&new) {
        return Err(Fail::fatal(format!("'{new}' is not a valid branch name")));
    }
    let (old_full, new_full) = (format!("refs/heads/{old}"), format!("refs/heads/{new}"));
    let old_tip = refs::resolve(repo, &old_full)?;
    let unborn_current = old_tip.is_none() && current.branch() == Some(old.as_str());
    if old_tip.is_none() && !unborn_current {
        return Err(Fail::fatal(format!("no branch named '{old}'")));
    }
    if old != new && refs::resolve(repo, &new_full)?.is_some() {
        if !o.force {
            return Err(Fail::fatal(format!(
                "a branch named '{new}' already exists"
            )));
        }
        refuse_if_checked_out(repo, &new_full, &new)?;
    }
    if let Some(tip) = old_tip {
        refs::write_direct(repo, &new_full, &tip)?;
        if old != new {
            refs::delete(repo, &old_full)?;
        }
    }
    repoint_heads(repo, &old_full, &new_full)
}

/// Every worktree whose HEAD names the renamed branch follows it.
fn repoint_heads(repo: &Repo, old_full: &str, new_full: &str) -> R<()> {
    for wt in worktrees::list(repo)? {
        if matches!(&wt.head, Head::Branch { name, .. } if name == old_full) {
            crate::store::write_atomically(
                &wt.git_dir.join("HEAD"),
                format!("ref: {new_full}\n").as_bytes(),
            )?;
        }
    }
    Ok(())
}

fn list(cx: &Cx, repo: &Repo, o: &Options) -> R<()> {
    if o.verbose && o.format.is_some() {
        return Err(Fail::refuse("`-v` with `--format` is not in the contract"));
    }
    let mut listed: Vec<RefInfo> = Vec::new();
    if !o.remotes || o.all {
        listed.extend(refs::list(repo, "refs/heads/")?);
    }
    if o.remotes || o.all {
        listed.extend(refs::list(repo, "refs/remotes/")?);
    }
    listed.retain(|r| matches_branch(&r.name, &o.names));
    let head = head::read(repo)?;
    let rc = RefContext {
        repo,
        head_ref: refformat::head_ref(repo)?,
    };
    let mut rows = refformat::load_rows(repo, listed)?;
    refformat::sort(&mut rows, &o.sort, &rc)?;
    let detached = match &head {
        Head::Detached(oid) if !o.remotes => Some(detached_row(repo, oid)?),
        _ => None,
    };
    match &o.format {
        Some(format) => {
            for row in detached.iter().chain(rows.iter()) {
                cx.out(&format!("{}\n", refformat::expand(format, row, &rc)?));
            }
            Ok(())
        }
        None => print_plain(cx, repo, o, &rc, detached.as_ref(), &rows),
    }
}

fn matches_branch(full: &str, patterns: &[String]) -> bool {
    let short = full
        .strip_prefix("refs/heads/")
        .or_else(|| full.strip_prefix("refs/remotes/"))
        .unwrap_or(full);
    patterns.is_empty()
        || patterns
            .iter()
            .any(|p| crate::wildmatch::fnmatch(p, short, false))
}

fn detached_row(repo: &Repo, oid: &Oid) -> R<Row> {
    let name = format!("(HEAD detached at {})", repo.store.abbreviate(oid, 7)?);
    let mut rows = refformat::load_rows(
        repo,
        vec![RefInfo {
            name,
            oid: *oid,
            symref: None,
        }],
    )?;
    Ok(rows.remove(0))
}

fn print_plain(
    cx: &Cx,
    repo: &Repo,
    o: &Options,
    rc: &RefContext,
    detached: Option<&Row>,
    rows: &[Row],
) -> R<()> {
    let elsewhere = |row: &Row| -> R<bool> {
        Ok(worktrees::checked_out_elsewhere(repo, &row.info.name)?.is_some())
    };
    let shown = |row: &Row| -> String {
        match row.info.name.strip_prefix("refs/heads/") {
            Some(name) => name.to_string(),
            None => match row.info.name.strip_prefix("refs/remotes/") {
                Some(name) if o.all => format!("remotes/{name}"),
                Some(name) => match &row.info.symref {
                    Some(target) => {
                        format!("{name} -> {}", target.trim_start_matches("refs/remotes/"))
                    }
                    None => name.to_string(),
                },
                None => row.info.name.clone(),
            },
        }
    };
    let width = detached
        .into_iter()
        .chain(rows.iter())
        .map(|r| shown(r).chars().count())
        .max()
        .unwrap_or(0);
    for row in detached.into_iter().chain(rows.iter()) {
        let marker = if detached.is_some_and(|d| std::ptr::eq(d, row))
            || rc.head_ref.as_deref() == Some(&row.info.name)
        {
            "* "
        } else if elsewhere(row)? {
            "+ "
        } else {
            "  "
        };
        let name = shown(row);
        if o.verbose {
            let subject = row.commit.as_ref().map(|c| c.subject()).unwrap_or_default();
            let abbrev = repo.store.abbreviate(&row.info.oid, 7)?;
            cx.out(&format!("{marker}{name:<width$} {abbrev} {subject}\n"));
        } else {
            cx.out(&format!("{marker}{name}\n"));
        }
    }
    Ok(())
}
