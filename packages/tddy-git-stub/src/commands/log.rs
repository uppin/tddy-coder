//! `git log` and `git show` for commits (and `show` for trees and blobs), in the layouts the
//! contract names: the default one, `oneline`, and `--format=…` / `--pretty=format:…`.
//! Patch output belongs to the diff capability and is refused, not omitted.

use crate::args::{unsupported, Args, Tok};
use crate::commit::{read_commit, Commit};
use crate::cx::Cx;
use crate::fail::{Fail, R};
use crate::format::{self, Decorations, Layout};
use crate::head::{self, Head};
use crate::oid::Oid;
use crate::repo::Repo;
use crate::revparse::{resolve, resolve_commit};
use crate::store::Kind;
use crate::tree::{read_tree, MODE_TREE};
use crate::walk;

/// How each commit is laid out.
enum Style {
    Medium,
    Oneline,
    OnelineFull,
    /// `--format=` / `tformat:` — every entry ends with a newline.
    Terminated(String),
    /// `--pretty=format:` — a newline only between entries.
    Separated(String),
}

struct Options {
    style: Style,
    date: String,
    limit: Option<usize>,
    skip: usize,
    first_parent: bool,
    name_only: bool,
    name_status: bool,
    topo_order: bool,
    reverse: bool,
    no_patch: bool,
    follow: bool,
    paths: Vec<String>,
    revs: Vec<String>,
}

fn parse_style(value: &str) -> R<Style> {
    Ok(match value {
        "" => Style::Terminated(String::new()),
        "oneline" => Style::OnelineFull,
        "medium" => Style::Medium,
        _ if value.starts_with("format:") => Style::Separated(value["format:".len()..].to_string()),
        _ if value.starts_with("tformat:") => {
            Style::Terminated(value["tformat:".len()..].to_string())
        }
        _ if value.contains('%') => Style::Terminated(value.to_string()),
        other => {
            return Err(Fail::refuse(format!(
                "log layout `{other}` is not in the contract"
            )))
        }
    })
}

fn parse_count(text: &str) -> R<usize> {
    text.parse()
        .map_err(|_| Fail::fatal(format!("'{text}': not an integer")))
}

fn parse(args: &[String], for_show: bool) -> R<Options> {
    let mut o = Options {
        style: Style::Medium,
        date: "default".to_string(),
        limit: None,
        skip: 0,
        first_parent: false,
        name_only: false,
        name_status: false,
        topo_order: false,
        reverse: false,
        no_patch: false,
        follow: false,
        paths: Vec::new(),
        revs: Vec::new(),
    };
    let mut a = Args::new(args);
    let cmd = if for_show { "show" } else { "log" };
    while let Some(tok) = a.next() {
        match tok {
            Tok::Long("oneline", None) => o.style = Style::Oneline,
            Tok::Long("format" | "pretty", Some(v)) => o.style = parse_style(v)?,
            Tok::Long("pretty", None) => o.style = Style::Medium,
            Tok::Long("date", v) => o.date = a.long_value("date", v)?.to_string(),
            Tok::Long("first-parent", None) if !for_show => o.first_parent = true,
            Tok::Long("topo-order", None) if !for_show => o.topo_order = true,
            Tok::Long("reverse", None) if !for_show => o.reverse = true,
            Tok::Long("max-count", v) if !for_show => {
                o.limit = Some(parse_count(a.long_value("max-count", v)?)?)
            }
            Tok::Long("skip", v) if !for_show => o.skip = parse_count(a.long_value("skip", v)?)?,
            Tok::Long("no-decorate", None) | Tok::Long("decorate", Some("no")) => {}
            Tok::Short('n') if !for_show => o.limit = Some(parse_count(a.short_value('n')?)?),
            Tok::Short(d) if d.is_ascii_digit() && !for_show => {
                let rest = a.cluster_rest().unwrap_or("");
                o.limit = Some(parse_count(&format!("{d}{rest}"))?);
            }
            Tok::Short('s') | Tok::Long("no-patch", None) if for_show => o.no_patch = true,
            Tok::Long("name-only", None) if for_show => o.name_only = true,
            Tok::Long("name-status", None) if for_show => o.name_status = true,
            // `--not` / `--remotes` stay as sentinels for `select`, which has the repo.
            Tok::Long("not", None) if !for_show => o.revs.push("--not".to_string()),
            Tok::Long("remotes", None) if !for_show => o.revs.push("--remotes".to_string()),
            Tok::Long("all", None) if !for_show => o.revs.push("--all".to_string()),
            Tok::Long("follow", None) if !for_show => o.follow = true,
            Tok::DashDash => {
                let rest = a.rest();
                if for_show {
                    if !rest.is_empty() {
                        return Err(Fail::refuse(
                            "a pathspec after `--` is not in the contract for `show`",
                        ));
                    }
                } else {
                    o.paths.extend(rest.iter().map(|s| s.to_string()));
                }
            }
            Tok::Pos(rev) => o.revs.push(rev.to_string()),
            other => return Err(unsupported(cmd, other)),
        }
    }
    Ok(o)
}

pub(crate) fn unknown_revision(rev: &str) -> Fail {
    Fail::Raw(
        128,
        format!("fatal: ambiguous argument '{rev}': unknown revision or path not in the working tree.\nUse '--' to separate paths from revisions, like this:\n'git <command> [<revision>...] -- [<file>...]'\n"),
    )
}

/// `(include, exclude)` commits named by the revision arguments.
fn select(repo: &Repo, revs: &[String]) -> R<(Vec<Oid>, Vec<Oid>)> {
    let (mut include, mut exclude) = (Vec::new(), Vec::new());
    let commit_of = |spec: &str| -> R<Oid> {
        resolve_commit(repo, spec)?.ok_or_else(|| unknown_revision(spec))
    };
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
            exclude.push(commit_of(rev)?);
            continue;
        }
        if rev.contains("...") {
            return Err(Fail::refuse(
                "symmetric ranges (`A...B`) are not in the contract",
            ));
        }
        if let Some((from, to)) = rev.split_once("..") {
            exclude.push(commit_of(if from.is_empty() { "HEAD" } else { from })?);
            include.push(commit_of(if to.is_empty() { "HEAD" } else { to })?);
        } else if let Some(negated) = rev.strip_prefix('^') {
            exclude.push(commit_of(negated)?);
        } else {
            include.push(commit_of(rev)?);
        }
    }
    if include.is_empty() {
        include.push(head_commit(repo)?);
    }
    Ok((include, exclude))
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

/// Keep the commits that touch `path`, newest first. With `follow`, the name the file
/// had is tracked backwards: when a commit renamed another path onto the tracked one,
/// the older name is tracked from there. A commit touches the path when its entry at
/// the tracked name differs from its first parent's.
fn touching(
    repo: &Repo,
    commits: Vec<(Oid, Commit)>,
    path: &str,
    follow: bool,
) -> R<Vec<(Oid, Commit)>> {
    let mut name = path.to_string();
    let mut kept = Vec::new();
    for (oid, commit) in commits {
        let tree = crate::tree::flatten(&repo.store, &commit.tree)?;
        let parent_tree = match commit.parents.first() {
            Some(parent) => {
                let parent = read_commit(&repo.store, parent)?;
                crate::tree::flatten(&repo.store, &parent.tree)?
            }
            None => crate::tree::Flat::new(),
        };
        let here = tree.get(&name);
        if here != parent_tree.get(&name) {
            kept.push((oid, commit.clone()));
        }
        if follow && here.is_some() && !parent_tree.contains_key(&name) {
            let removed: Vec<(String, crate::tree::Entry)> = parent_tree
                .iter()
                .filter(|(p, _)| !tree.contains_key(*p))
                .map(|(p, e)| (p.clone(), *e))
                .collect();
            let added: Vec<(String, crate::tree::Entry)> = tree
                .iter()
                .filter(|(p, _)| !parent_tree.contains_key(*p))
                .map(|(p, e)| (p.clone(), *e))
                .collect();
            if let Some(pair) = crate::rename::detect(repo, &removed, &added)?
                .into_iter()
                .find(|pair| pair.to == name)
            {
                name = pair.from;
            }
        }
    }
    Ok(kept)
}

/// Children before their parents, newest committer date first among the commits
/// whose children have all been shown: `git log --topo-order`.
fn topo_order(commits: Vec<(Oid, Commit)>) -> Vec<(Oid, Commit)> {
    use std::collections::{HashMap, HashSet};
    let in_set: HashSet<Oid> = commits.iter().map(|(oid, _)| *oid).collect();
    let mut children_left: HashMap<Oid, usize> = commits.iter().map(|(oid, _)| (*oid, 0)).collect();
    for (_, commit) in &commits {
        for parent in &commit.parents {
            if in_set.contains(parent) {
                *children_left.get_mut(parent).unwrap() += 1;
            }
        }
    }
    let mut by_oid: HashMap<Oid, (usize, Commit)> = commits
        .into_iter()
        .enumerate()
        .map(|(at, (oid, commit))| (oid, (at, commit)))
        .collect();
    let mut ordered = Vec::new();
    while !by_oid.is_empty() {
        let next = by_oid
            .iter()
            .filter(|(oid, _)| children_left[*oid] == 0)
            .max_by_key(|(_, (at, commit))| (commit.committer.when.unix, std::cmp::Reverse(*at)))
            .map(|(oid, _)| *oid)
            .expect("a finite history always has a commit with no unshown child");
        let (_, commit) = by_oid.remove(&next).unwrap();
        for parent in &commit.parents {
            if let Some(count) = children_left.get_mut(parent) {
                *count -= 1;
            }
        }
        ordered.push((next, commit));
    }
    ordered
}

pub fn run_log(cx: &Cx, args: &[String]) -> R<()> {
    let opts = parse(args, false)?;
    let repo = Repo::discover(cx)?;
    if opts.paths.len() > 1 || (opts.follow && opts.paths.len() != 1) {
        return Err(Fail::refuse(
            "`log` with a pathspec takes exactly one path in the contract (`--follow` needs one)",
        ));
    }
    let (include, exclude) = select(&repo, &opts.revs)?;
    let mut commits = walk::walk(&repo, &include, &exclude, opts.first_parent)?;
    if let Some(path) = opts.paths.first() {
        commits = touching(&repo, commits, path, opts.follow)?;
    }
    if opts.topo_order {
        commits = topo_order(commits);
    }
    commits.drain(..opts.skip.min(commits.len()));
    if let Some(limit) = opts.limit {
        commits.truncate(limit);
    }
    if opts.reverse {
        commits.reverse();
    }
    let decorations = Decorations::load(&repo)?;
    let layout = Layout {
        repo: &repo,
        decorations: Some(&decorations),
        date_format: &opts.date,
    };
    print_commits(cx, &opts.style, &commits, &layout, true)
}

/// Print `commits`; `first` says whether nothing has been printed before them, which matters to
/// the layouts that separate entries rather than terminate each.
fn print_commits(
    cx: &Cx,
    style: &Style,
    commits: &[(Oid, Commit)],
    layout: &Layout,
    first: bool,
) -> R<()> {
    for (i, (oid, commit)) in commits.iter().enumerate() {
        let leading = !(first && i == 0);
        let text = match style {
            Style::Medium => {
                let block = format::medium(oid, commit, layout)?;
                if leading {
                    format!("\n{block}")
                } else {
                    block
                }
            }
            Style::Oneline => format!(
                "{}{} {}\n",
                layout.repo.store.abbreviate(oid, 7)?,
                oneline_decoration(oid, layout),
                commit.subject()
            ),
            Style::OnelineFull => format!("{oid} {}\n", commit.subject()),
            Style::Terminated(f) => format!("{}\n", format::expand(f, oid, commit, layout)?),
            Style::Separated(f) => {
                let body = format::expand(f, oid, commit, layout)?;
                if leading {
                    format!("\n{body}")
                } else {
                    body
                }
            }
        };
        cx.out(&text);
    }
    Ok(())
}

/// `--oneline` shows decorations only on a terminal; the stub is never on one.
fn oneline_decoration(_oid: &Oid, _layout: &Layout) -> String {
    String::new()
}

pub fn run_show(cx: &Cx, args: &[String]) -> R<()> {
    let opts = parse(args, true)?;
    let repo = Repo::discover(cx)?;
    let specs = if opts.revs.is_empty() {
        vec!["HEAD".to_string()]
    } else {
        opts.revs.clone()
    };
    let decorations = Decorations::load(&repo)?;
    let layout = Layout {
        repo: &repo,
        decorations: Some(&decorations),
        date_format: &opts.date,
    };
    for (i, spec) in specs.iter().enumerate() {
        let oid = resolve(&repo, spec)?.ok_or_else(|| missing(&repo, spec))?;
        let object = repo.store.get(&oid)?;
        match object.kind {
            Kind::Commit => {
                let commit = Commit::parse(&object.body)?;
                if opts.name_only || opts.name_status {
                    // With an empty format git prints only the names; otherwise the
                    // header block, a blank line, then the names.
                    let blank_header = matches!(&opts.style, Style::Terminated(f) if f.is_empty());
                    if !blank_header {
                        print_commits(cx, &opts.style, &[(oid, commit.clone())], &layout, i == 0)?;
                        cx.out("\n");
                    }
                    print_show_names(cx, &repo, &commit, opts.name_status)?;
                } else {
                    refuse_patch(&repo, &commit, &opts)?;
                    print_commits(cx, &opts.style, &[(oid, commit)], &layout, i == 0)?;
                }
            }
            Kind::Tree => show_tree(cx, &repo, spec, &oid)?,
            Kind::Blob => cx.out_bytes(&object.body),
        }
    }
    Ok(())
}

/// A commit's patch is diff output; a commit that changes nothing has none to print.
fn refuse_patch(repo: &Repo, commit: &Commit, opts: &Options) -> R<()> {
    if opts.no_patch {
        return Ok(());
    }
    let parent_tree = match commit.parents.first() {
        Some(parent) => Some(read_commit(&repo.store, parent)?.tree),
        None => None,
    };
    let empty = parent_tree.is_none() && read_tree(&repo.store, &commit.tree)?.is_empty();
    if parent_tree == Some(commit.tree) || empty {
        return Ok(());
    }
    Err(Fail::refuse(
        "a commit's patch is diff output; pass -s (TODO(git-stub-diff))",
    ))
}

/// The names a commit changed (its first parent is the other side), renames paired.
fn print_show_names(cx: &Cx, repo: &Repo, commit: &Commit, status: bool) -> R<()> {
    let new = crate::tree::flatten(&repo.store, &commit.tree)?;
    let old = match commit.parents.first() {
        Some(parent) => {
            let parent = read_commit(&repo.store, parent)?;
            crate::tree::flatten(&repo.store, &parent.tree)?
        }
        None => crate::tree::Flat::new(),
    };
    let removed: Vec<(String, crate::tree::Entry)> = old
        .iter()
        .filter(|(p, _)| !new.contains_key(*p))
        .map(|(p, e)| (p.clone(), *e))
        .collect();
    let added: Vec<(String, crate::tree::Entry)> = new
        .iter()
        .filter(|(p, _)| !old.contains_key(*p))
        .map(|(p, e)| (p.clone(), *e))
        .collect();
    let renames = crate::rename::detect(repo, &removed, &added)?;
    let renamed_from: std::collections::HashMap<&str, &str> = renames
        .iter()
        .map(|r| (r.to.as_str(), r.from.as_str()))
        .collect();
    let renamed_away: std::collections::HashSet<&str> =
        renames.iter().map(|r| r.from.as_str()).collect();
    let mut paths: Vec<&String> = old.keys().chain(new.keys()).collect();
    paths.sort();
    paths.dedup();
    for path in paths {
        if renamed_away.contains(path.as_str()) {
            continue;
        }
        if let Some(from) = renamed_from.get(path.as_str()) {
            if status {
                cx.out(&format!("R\t{from}\t{path}\n"));
            } else {
                cx.out(&format!("{path}\n"));
            }
            continue;
        }
        match (old.get(path), new.get(path)) {
            (None, Some(_)) if status => cx.out(&format!("A\t{path}\n")),
            (Some(_), None) if status => cx.out(&format!("D\t{path}\n")),
            (Some(a), Some(b)) if a != b && status => cx.out(&format!("M\t{path}\n")),
            (None, Some(_)) | (Some(_), None) => cx.out(&format!("{path}\n")),
            (Some(a), Some(b)) if a != b => cx.out(&format!("{path}\n")),
            _ => {}
        }
    }
    Ok(())
}

fn missing(repo: &Repo, spec: &str) -> Fail {
    if let Some((rev, path)) = spec.split_once(':') {
        if !rev.is_empty() && matches!(resolve(repo, rev), Ok(Some(_))) {
            return Fail::fatal(format!("path '{path}' does not exist in '{rev}'"));
        }
    }
    unknown_revision(spec)
}

fn show_tree(cx: &Cx, repo: &Repo, spec: &str, oid: &Oid) -> R<()> {
    let mut text = format!("tree {spec}\n\n");
    for entry in read_tree(&repo.store, oid)? {
        let slash = if entry.mode == MODE_TREE { "/" } else { "" };
        text.push_str(&format!("{}{slash}\n", entry.name));
    }
    cx.out(&text);
    Ok(())
}
