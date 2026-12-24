//! `git rev-list`: list commits, count them, abbreviate them, compare the sides of a
//! symmetric range. Revision syntax mirrors `log` and adds `...`.

use crate::args::{unsupported, Args, Tok};
use crate::commands::unknown_revision;
use crate::commit::Commit;
use crate::cx::Cx;
use crate::diffs::merge_base::best_common_all;
use crate::fail::{Fail, R};
use crate::head::{self, Head};
use crate::oid::Oid;
use crate::repo::Repo;
use crate::revparse::{resolve, resolve_commit};
use crate::walk;

struct Options {
    count: bool,
    left_right: bool,
    first_parent: bool,
    /// `Some(true)` is `--merges`, `Some(false)` is `--no-merges`.
    merges: Option<bool>,
    reverse: bool,
    limit: Option<usize>,
    no_walk: bool,
    abbrev: bool,
    revs: Vec<String>,
}

fn parse_count(text: &str) -> R<usize> {
    text.parse()
        .map_err(|_| Fail::fatal(format!("'{text}': not an integer")))
}

fn parse(args: &[String]) -> R<Options> {
    let mut o = Options {
        count: false,
        left_right: false,
        first_parent: false,
        merges: None,
        reverse: false,
        limit: None,
        no_walk: false,
        abbrev: false,
        revs: Vec::new(),
    };
    let mut a = Args::new(args);
    while let Some(tok) = a.next() {
        match tok {
            Tok::Long("count", None) => o.count = true,
            Tok::Long("left-right", None) => o.left_right = true,
            Tok::Long("first-parent", None) => o.first_parent = true,
            Tok::Long("merges", None) => o.merges = Some(true),
            Tok::Long("no-merges", None) => o.merges = Some(false),
            Tok::Long("reverse", None) => o.reverse = true,
            Tok::Short('n') => o.limit = Some(parse_count(a.short_value('n')?)?),
            Tok::Long("no-walk", None | Some("unsorted")) => o.no_walk = true,
            Tok::Long("abbrev-commit", None) => o.abbrev = true,
            // `--not` negates every revision after it; `--remotes` names every
            // remote-tracking ref. Both stay as sentinels for `select`, which has the repo.
            Tok::Long("not", None) => o.revs.push("--not".to_string()),
            Tok::Long("remotes", None) => o.revs.push("--remotes".to_string()),
            Tok::Long("all", None) => o.revs.push("--all".to_string()),
            Tok::Pos(rev) => o.revs.push(rev.to_string()),
            Tok::DashDash => {
                let rest = a.rest();
                if !rest.is_empty() {
                    return Err(Fail::refuse(
                        "a pathspec after `--` is not in the contract for `rev-list`",
                    ));
                }
            }
            other => return Err(unsupported("rev-list", other)),
        }
    }
    Ok(o)
}

fn commit_of(repo: &Repo, spec: &str) -> R<Oid> {
    resolve_commit(repo, spec)?.ok_or_else(|| unknown_revision(spec))
}

fn head_commit(repo: &Repo) -> R<Oid> {
    match head::read(repo)? {
        Head::Branch { oid: Some(oid), .. } | Head::Detached(oid) => Ok(oid),
        Head::Branch { name, oid: None } => Err(Fail::fatal(format!(
            "your current branch '{}' does not have any commits yet",
            name.strip_prefix("refs/heads/").unwrap_or(&name)
        ))),
    }
}

/// `(include, exclude)` commits named by the revision arguments. A symmetric range contributes
/// both tips and excludes their merge-bases, which is the union `--left-right` splits by side.
fn select(repo: &Repo, revs: &[String]) -> R<(Vec<Oid>, Vec<Oid>)> {
    let (mut include, mut exclude) = (Vec::new(), Vec::new());
    let mut negated = false;
    for rev in revs {
        if rev == "--not" {
            negated = true;
            continue;
        }
        if rev == "--remotes" {
            for info in crate::refs::list(repo, "refs/remotes/")? {
                if negated {
                    exclude.push(info.oid);
                } else {
                    include.push(info.oid);
                }
            }
            continue;
        }
        if rev == "--all" {
            for info in crate::refs::list(repo, "refs/")? {
                if negated {
                    exclude.push(info.oid);
                } else {
                    include.push(info.oid);
                }
            }
            continue;
        }
        if negated {
            exclude.push(commit_of(repo, rev)?);
            continue;
        }
        if let Some((from, to)) = rev.split_once("...") {
            let a = commit_of(repo, if from.is_empty() { "HEAD" } else { from })?;
            let b = commit_of(repo, if to.is_empty() { "HEAD" } else { to })?;
            include.push(a);
            include.push(b);
            exclude.extend(best_common_all(repo, &[a, b])?);
        } else if let Some((from, to)) = rev.split_once("..") {
            exclude.push(commit_of(
                repo,
                if from.is_empty() { "HEAD" } else { from },
            )?);
            include.push(commit_of(repo, if to.is_empty() { "HEAD" } else { to })?);
        } else if let Some(negated) = rev.strip_prefix('^') {
            exclude.push(commit_of(repo, negated)?);
        } else {
            include.push(commit_of(repo, rev)?);
        }
    }
    if include.is_empty() {
        include.push(head_commit(repo)?);
    }
    Ok((include, exclude))
}

pub fn run(cx: &Cx, args: &[String]) -> R<()> {
    let opts = parse(args)?;
    let repo = Repo::discover(cx)?;
    if opts.no_walk {
        return no_walk(cx, &repo, &opts);
    }
    if opts.left_right {
        return left_right(cx, &repo, &opts);
    }
    let (include, exclude) = select(&repo, &opts.revs)?;
    let commits = walk::walk(&repo, &include, &exclude, opts.first_parent)?;
    let shown = finish(commits, &opts);
    if opts.count {
        cx.out(&format!("{}\n", shown.len()));
        return Ok(());
    }
    for (oid, _) in &shown {
        cx.out(&format!("{}\n", show_id(&repo, oid, opts.abbrev)?));
    }
    Ok(())
}

/// The listed revisions themselves, in order, without walking anywhere.
fn no_walk(cx: &Cx, repo: &Repo, opts: &Options) -> R<()> {
    let mut shown: Vec<(Oid, Option<Commit>)> = Vec::new();
    for rev in &opts.revs {
        if rev.contains("..") || rev.starts_with('^') {
            return Err(Fail::refuse("ranges are not supported with `--no-walk`"));
        }
        let oid = resolve(repo, rev)?.ok_or_else(|| unknown_revision(rev))?;
        let commit = match repo.store.read(&oid)? {
            Some(o) if o.kind == crate::store::Kind::Commit => Some(Commit::parse(&o.body)?),
            _ => None,
        };
        shown.push((oid, commit));
    }
    let mut kept: Vec<(Oid, Option<Commit>)> = shown
        .into_iter()
        .filter(|(_, commit)| match (opts.merges, commit) {
            (None, _) => true,
            (Some(true), Some(c)) => c.parents.len() >= 2,
            (Some(false), Some(c)) => c.parents.len() < 2,
            (Some(_), None) => false,
        })
        .collect();
    if let Some(limit) = opts.limit {
        kept.truncate(limit);
    }
    if opts.reverse {
        kept.reverse();
    }
    if opts.count {
        cx.out(&format!("{}\n", kept.len()));
        return Ok(());
    }
    for (oid, _) in &kept {
        cx.out(&format!("{}\n", show_id(repo, oid, opts.abbrev)?));
    }
    Ok(())
}

/// The symmetric difference with each side marked, merged newest first.
fn left_right(cx: &Cx, repo: &Repo, opts: &Options) -> R<()> {
    let [range] = opts.revs.as_slice() else {
        return Err(Fail::refuse(
            "`--left-right` needs exactly one symmetric range",
        ));
    };
    let Some((from, to)) = range.split_once("...") else {
        return Err(Fail::refuse(
            "`--left-right` needs a symmetric range (`A...B`)",
        ));
    };
    if from.contains("..") || to.contains("..") {
        return Err(Fail::refuse(format!(
            "revision `{range}` is not in the contract"
        )));
    }
    let a = commit_of(repo, if from.is_empty() { "HEAD" } else { from })?;
    let b = commit_of(repo, if to.is_empty() { "HEAD" } else { to })?;
    let left = walk::walk(repo, &[a], &[b], opts.first_parent)?;
    let right = walk::walk(repo, &[b], &[a], opts.first_parent)?;
    let mut merged: Vec<(char, Oid, Commit)> = Vec::new();
    let (mut l, mut r) = (left.iter().peekable(), right.iter().peekable());
    loop {
        let take_left = match (l.peek(), r.peek()) {
            (Some((_, lc)), Some((_, rc))) => lc.committer.when.unix >= rc.committer.when.unix,
            (Some(_), None) => true,
            (None, Some(_)) => false,
            (None, None) => break,
        };
        if take_left {
            let (oid, commit) = l.next().unwrap();
            merged.push(('<', *oid, commit.clone()));
        } else {
            let (oid, commit) = r.next().unwrap();
            merged.push(('>', *oid, commit.clone()));
        }
    }
    let mut kept: Vec<(char, Oid, Commit)> = merged
        .into_iter()
        .filter(|(_, _, c)| keep_merges(c, opts.merges))
        .collect();
    if let Some(limit) = opts.limit {
        kept.truncate(limit);
    }
    if opts.reverse {
        kept.reverse();
    }
    if opts.count {
        let left_count = kept.iter().filter(|(s, _, _)| *s == '<').count();
        cx.out(&format!("{}\t{}\n", left_count, kept.len() - left_count));
        return Ok(());
    }
    for (side, oid, _) in &kept {
        cx.out(&format!("{side}{}\n", show_id(repo, oid, opts.abbrev)?));
    }
    Ok(())
}

fn keep_merges(commit: &Commit, merges: Option<bool>) -> bool {
    match merges {
        None => true,
        Some(true) => commit.parents.len() >= 2,
        Some(false) => commit.parents.len() < 2,
    }
}

fn finish(commits: Vec<(Oid, Commit)>, opts: &Options) -> Vec<(Oid, Commit)> {
    let mut kept: Vec<(Oid, Commit)> = commits
        .into_iter()
        .filter(|(_, c)| keep_merges(c, opts.merges))
        .collect();
    if let Some(limit) = opts.limit {
        kept.truncate(limit);
    }
    if opts.reverse {
        kept.reverse();
    }
    kept
}

fn show_id(repo: &Repo, oid: &Oid, abbrev: bool) -> R<String> {
    if abbrev {
        repo.store.abbreviate(oid, 7)
    } else {
        Ok(oid.hex())
    }
}
