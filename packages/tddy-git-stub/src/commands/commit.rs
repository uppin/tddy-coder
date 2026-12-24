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
    no_edit: bool,
}

pub fn run(cx: &Cx, args: &[String]) -> R<()> {
    let opts = parse(args)?;
    let repo = Repo::discover(cx)?;
    repo.work_tree()?;
    let merge_head = crate::merges::read_state(&repo, "MERGE_HEAD")
        .and_then(|text| crate::oid::Oid::from_hex(text.trim()));
    if opts.messages.is_empty() && merge_head.is_none() && !opts.no_edit {
        return Err(Fail::refuse(
            "`git commit` without -m would open an editor, which the stub does not start",
        ));
    }
    if opts.messages.is_empty() && opts.no_edit && merge_head.is_none() {
        return Err(Fail::refuse(
            "`git commit --no-edit` with no merge in progress has no message to keep",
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
    // A conflict still open refuses the commit wholesale, listing the paths as `U`.
    let conflicts = crate::unmerged::load(&repo)?;
    if !conflicts.is_empty() {
        for path in conflicts.keys() {
            cx.out(&format!("U\t{path}\n"));
        }
        return Err(Fail::Raw(
            128,
            "error: Committing is not possible because you have unmerged files.\n\
             hint: Fix them up in the work tree, and then use 'git add/rm <file>'\n\
             hint: as appropriate to mark resolution and make a commit.\n\
             fatal: Exiting because of an unresolved conflict.\n"
                .to_string(),
        ));
    }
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
    // A concluded merge commits even when the resolution kept HEAD's tree exactly.
    let nothing = merge_head.is_none()
        && (parent_tree == Some(tree) || (parent_tree.is_none() && idx.is_empty()));
    if nothing && !opts.allow_empty {
        return nothing_to_commit(cx, &repo, &head, &head_flat, &idx);
    }
    let message = if !opts.messages.is_empty() {
        clean_message(&opts.messages.join("\n\n"))
    } else {
        // Concluding a merge without an editor: the recorded merge message, kept
        // as it stands (its `# Conflicts:` section included, as git keeps it).
        crate::merges::read_state(&repo, "MERGE_MSG")
            .map(|text| clean_message(&text))
            .unwrap_or_default()
    };
    if message.is_empty() {
        return Err(Fail::Raw(
            1,
            "Aborting commit due to empty commit message.\n".to_string(),
        ));
    }
    let (author, committer) = identities(cx, &repo, &opts)?;
    let mut parents: Vec<crate::oid::Oid> = head.oid().into_iter().collect();
    if let Some(other) = merge_head {
        if !parents.contains(&other) {
            parents.push(other);
        }
    }
    let commit = Commit {
        tree,
        parents,
        author: author.clone(),
        committer: committer.clone(),
        message,
    };
    let oid = write_commit(&repo.store, &commit)?;
    advance_head(&repo, &oid)?;
    if merge_head.is_some() {
        crate::merges::clear_merge_state(&repo)?;
    }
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
        no_edit: false,
    };
    let mut a = Args::new(args);
    while let Some(tok) = a.next() {
        match tok {
            Tok::Short('a') | Tok::Long("all", None) => opts.all = true,
            Tok::Short('q') | Tok::Long("quiet", None) => opts.quiet = true,
            Tok::Short('n') | Tok::Long("no-verify", None) => opts.no_verify = true,
            Tok::Long("allow-empty", None) => opts.allow_empty = true,
            Tok::Long("no-edit", None) => opts.no_edit = true,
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
