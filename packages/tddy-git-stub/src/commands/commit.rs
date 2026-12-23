//! `git commit [-a] [-q] [-n] [--allow-empty] [--author=<a>] [--date=<d>] -m <msg>…`

use crate::args::{unsupported, Args, Tok};
use crate::commit::{clean_message, write_commit, Commit};
use crate::cx::Cx;
use crate::date;
use crate::fail::{Fail, R};
use crate::head::{self, Head};
use crate::ident::{self, Role, Signature};
use crate::index;
use crate::repo::Repo;
use crate::stat;
use crate::status::{self, Untracked};
use crate::tree::{write_flat, Flat};
use crate::workdir;

use super::status::long;
use super::util::{advance_head, refuse_if_hooks};

struct Options {
    all: bool,
    quiet: bool,
    no_verify: bool,
    allow_empty: bool,
    messages: Vec<String>,
    author: Option<String>,
    date: Option<String>,
}

pub fn run(cx: &Cx, args: &[String]) -> R<()> {
    let opts = parse(args)?;
    let repo = Repo::discover(cx)?;
    repo.work_tree()?;
    if opts.messages.is_empty() {
        return Err(Fail::refuse(
            "`git commit` without -m would open an editor, which the stub does not start",
        ));
    }
    if repo.config.bool("commit.gpgsign") == Some(true) {
        return Err(Fail::refuse(
            "commit.gpgsign is true and the stub cannot sign",
        ));
    }
    let mut hooks = vec!["prepare-commit-msg", "post-commit"];
    if !opts.no_verify {
        hooks.extend(["pre-commit", "commit-msg"]);
    }
    refuse_if_hooks(&repo, &hooks)?;
    let mut idx = index::load(&repo)?;
    if opts.all {
        stage_tracked_changes(&repo, &mut idx)?;
    }
    let head = head::read(&repo)?;
    let head_flat = head::head_flat(&repo)?;
    let tree = write_flat(&repo.store, &idx)?;
    let parent_tree = match head.oid() {
        Some(oid) => Some(crate::commit::read_commit(&repo.store, &oid)?.tree),
        None => None,
    };
    let nothing = parent_tree == Some(tree) || (parent_tree.is_none() && idx.is_empty());
    if nothing && !opts.allow_empty {
        return nothing_to_commit(cx, &repo, &head, &head_flat, &idx);
    }
    let message = clean_message(&opts.messages.join("\n\n"));
    if message.is_empty() {
        return Err(Fail::Raw(
            1,
            "Aborting commit due to empty commit message.\n".to_string(),
        ));
    }
    let (author, committer) = identities(cx, &repo, &opts)?;
    let commit = Commit {
        tree,
        parents: head.oid().into_iter().collect(),
        author: author.clone(),
        committer: committer.clone(),
        message,
    };
    let oid = write_commit(&repo.store, &commit)?;
    advance_head(&repo, &oid)?;
    index::save(&repo, &idx)?;
    if !opts.quiet {
        let summary = summary(&repo, &head, &oid, &commit, &head_flat, &idx)?;
        cx.out(&summary);
    }
    Ok(())
}

fn parse(args: &[String]) -> R<Options> {
    let mut opts = Options {
        all: false,
        quiet: false,
        no_verify: false,
        allow_empty: false,
        messages: Vec::new(),
        author: None,
        date: None,
    };
    let mut a = Args::new(args);
    while let Some(tok) = a.next() {
        match tok {
            Tok::Short('a') | Tok::Long("all", None) => opts.all = true,
            Tok::Short('q') | Tok::Long("quiet", None) => opts.quiet = true,
            Tok::Short('n') | Tok::Long("no-verify", None) => opts.no_verify = true,
            Tok::Long("allow-empty", None) => opts.allow_empty = true,
            Tok::Short('m') => opts.messages.push(a.short_value('m')?.to_string()),
            Tok::Long("message", v) => opts.messages.push(a.long_value("message", v)?.to_string()),
            Tok::Long("author", v) => opts.author = Some(a.long_value("author", v)?.to_string()),
            Tok::Long("date", v) => opts.date = Some(a.long_value("date", v)?.to_string()),
            other => return Err(unsupported("commit", other)),
        }
    }
    Ok(opts)
}

/// `-a`: re-stage every tracked file that changed and stage the removal of those that are gone.
fn stage_tracked_changes(repo: &Repo, idx: &mut Flat) -> R<()> {
    let paths: Vec<String> = idx.keys().cloned().collect();
    for path in paths {
        match workdir::store_entry(repo, &path)? {
            Some(entry) => {
                idx.insert(path, entry);
            }
            None => {
                idx.remove(&path);
            }
        }
    }
    Ok(())
}

fn nothing_to_commit(cx: &Cx, repo: &Repo, head: &Head, head_flat: &Flat, idx: &Flat) -> R<()> {
    let report = status::compute(repo, head_flat, idx, Untracked::Normal)?;
    cx.out(&long(repo, head, &report, true)?);
    Err(Fail::Silent(1))
}

fn identities(cx: &Cx, repo: &Repo, opts: &Options) -> R<(Signature, Signature)> {
    let mut author = ident::signature(cx, &repo.config, Role::Author)?;
    let committer = ident::signature(cx, &repo.config, Role::Committer)?;
    if let Some(text) = &opts.author {
        let (name, email) = text
            .strip_suffix('>')
            .and_then(|t| t.split_once(" <").or_else(|| t.split_once('<')))
            .ok_or_else(|| {
                Fail::fatal(format!(
                    "--author '{text}' is not 'Name <email>' and matches no existing author"
                ))
            })?;
        author.name = name.trim().to_string();
        author.email = email.to_string();
    }
    if let Some(text) = &opts.date {
        author.when =
            date::parse(text).ok_or_else(|| Fail::fatal(format!("invalid date format: {text}")))?;
    }
    Ok((author, committer))
}

/// What a successful commit prints: `[branch abbrev] subject`, the diffstat, the mode lines.
fn summary(
    repo: &Repo,
    head: &Head,
    oid: &crate::oid::Oid,
    commit: &Commit,
    before: &Flat,
    after: &Flat,
) -> R<String> {
    let place = match head.branch() {
        Some(name) => name.to_string(),
        None => "detached HEAD".to_string(),
    };
    let root = if commit.parents.is_empty() {
        " (root-commit)"
    } else {
        ""
    };
    let mut out = format!(
        "[{place}{root} {}] {}\n",
        repo.store.abbreviate(oid, 7)?,
        commit.subject()
    );
    if commit.author.name != commit.committer.name || commit.author.email != commit.committer.email
    {
        out.push_str(&format!(
            " Author: {} <{}>\n",
            commit.author.name, commit.author.email
        ));
    }
    let changes = stat::changes(repo, before, after)?;
    out.push_str(&stat::render_shortstat(repo, &changes)?);
    out.push_str(&stat::render_summary(&changes));
    Ok(out)
}
