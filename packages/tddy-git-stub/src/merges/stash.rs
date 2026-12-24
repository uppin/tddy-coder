//! `git stash`: the stack is a chain of stash commits under `refs/stash`, newest first.
//! Real git keeps the order in that ref's reflog, so the stub writes a real reflog file
//! (`.git/logs/refs/stash`) and reads the stack back from it — no reflog anywhere else.

use std::fs;

use crate::args::{unsupported, Args, Tok};
use crate::checkout;
use crate::commit::{read_commit, write_commit, Commit};
use crate::cx::Cx;
use crate::fail::{Fail, R};
use crate::head::{self, Head};
use crate::index;
use crate::oid::Oid;
use crate::repo::Repo;
use crate::tree::{write_flat, Entry, Flat};
use crate::unmerged;
use crate::workdir;

use super::{flat_of, identities, print_messages, treemerge};

const STASH_REF: &str = "refs/stash";

/// One stack entry: its commit and the subject `stash list` prints.
#[derive(Clone)]
struct StashEntry {
    oid: Oid,
    subject: String,
}

fn reflog_path(repo: &Repo) -> std::path::PathBuf {
    repo.common_dir.join("logs").join(STASH_REF)
}

/// The stack, newest first, from the reflog of `refs/stash`.
fn stack(repo: &Repo) -> R<Vec<StashEntry>> {
    let text = match fs::read_to_string(reflog_path(repo)) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(e.into()),
    };
    let mut entries = Vec::new();
    for line in text.lines() {
        // `<old> <new> <ident> <ts> <tz>\t<message>`: the entry is the new id.
        let Some(new) = line.split(' ').nth(1).and_then(Oid::from_hex) else {
            continue;
        };
        let subject = read_commit(&repo.store, &new)
            .map(|c| c.subject())
            .unwrap_or_default();
        entries.push(StashEntry { oid: new, subject });
    }
    entries.reverse();
    Ok(entries)
}

/// Rewrite the stack (a drop, or the first push): reflog lines in creation order and the
/// ref on the newest entry, or no ref at all when the stack is empty.
fn write_stack(repo: &Repo, entries_newest_first: &[StashEntry], cx: &Cx) -> R<()> {
    let path = reflog_path(repo);
    if entries_newest_first.is_empty() {
        crate::refs::delete(repo, STASH_REF)?;
        match fs::remove_file(&path) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(e.into()),
        }
        return Ok(());
    }
    let (_, committer) = identities(cx, repo)?;
    let mut lines = Vec::new();
    let mut previous = Oid::NULL;
    for entry in entries_newest_first.iter().rev() {
        lines.push(format!(
            "{previous} {} {} <{}> {} {}\t{}",
            entry.oid,
            committer.name,
            committer.email,
            committer.when.unix,
            committer.when.tz,
            entry.subject
        ));
        previous = entry.oid;
    }
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    crate::store::write_atomically(&path, format!("{}\n", lines.join("\n")).as_bytes())?;
    crate::refs::write_direct(repo, STASH_REF, &entries_newest_first[0].oid)?;
    Ok(())
}

/// `stash@{<n>}`, a full id, or nothing (the newest) as a stack position.
fn position(stack: &[StashEntry], spec: Option<&str>) -> R<usize> {
    let Some(spec) = spec else {
        if stack.is_empty() {
            return Err(Fail::fatal("no stash entries found"));
        }
        return Ok(0);
    };
    if let Some(rest) = spec
        .strip_prefix("stash@{")
        .and_then(|s| s.strip_suffix('}'))
    {
        let n: usize = rest
            .parse()
            .map_err(|_| Fail::fatal(format!("'{spec}' is not a stash reference")))?;
        if n >= stack.len() {
            return Err(Fail::fatal(format!("'{spec}' is not a stash reference")));
        }
        return Ok(n);
    }
    if let Some(oid) = Oid::from_hex(spec) {
        if let Some(at) = stack.iter().position(|e| e.oid == oid) {
            return Ok(at);
        }
    }
    Err(Fail::fatal(format!("'{spec}' is not a stash reference")))
}

pub fn run(cx: &Cx, args: &[String]) -> R<()> {
    let (verb, rest) = match args.split_first() {
        Some((word, rest)) => (word.as_str(), rest),
        None => ("push", &[][..]),
    };
    match verb {
        "push" => push(cx, rest),
        "list" => list(cx, rest),
        "apply" => apply(cx, rest, false),
        "pop" => apply(cx, rest, true),
        "drop" => drop(cx, rest),
        "show" => show(cx, rest),
        "clear" => {
            let repo = Repo::discover(cx)?;
            write_stack(&repo, &[], cx)
        }
        other => Err(Fail::refuse(format!(
            "`git stash {other}` is not in the contract"
        ))),
    }
}

struct PushOptions {
    quiet: bool,
    message: Option<String>,
    include_untracked: bool,
    keep_index: bool,
}

fn push(cx: &Cx, args: &[String]) -> R<()> {
    let mut o = PushOptions {
        quiet: false,
        message: None,
        include_untracked: false,
        keep_index: false,
    };
    let mut a = Args::new(args);
    while let Some(tok) = a.next() {
        match tok {
            Tok::Short('q') | Tok::Long("quiet", None) => o.quiet = true,
            Tok::Short('m') => o.message = Some(a.short_value('m')?.to_string()),
            Tok::Long("message", v) => o.message = Some(a.long_value("message", v)?.to_string()),
            Tok::Short('u') | Tok::Long("include-untracked", None) => o.include_untracked = true,
            Tok::Short('k') | Tok::Long("keep-index", None) => o.keep_index = true,
            Tok::Pos(_) | Tok::DashDash => {
                return Err(Fail::refuse(
                    "`git stash push` with a pathspec is not in the contract",
                ))
            }
            other => return Err(unsupported("stash push", other)),
        }
    }
    if o.keep_index {
        return Err(Fail::refuse(
            "`git stash push --keep-index` is not in the contract",
        ));
    }
    let repo = Repo::discover(cx)?;
    repo.work_tree()?;
    let head = head::read(&repo)?;
    let Some(head_oid) = head.oid() else {
        return Err(Fail::fatal("cannot stash on an unborn branch"));
    };
    let head_flat = flat_of(&repo, &head_oid)?;
    let idx = index::load(&repo)?;
    // The work-tree state of every tracked path, and what is untracked.
    let mut work_flat = Flat::new();
    for path in head_flat.keys().chain(idx.keys()) {
        if let Some(entry) = workdir::store_entry(&repo, path)? {
            work_flat.insert(path.clone(), entry);
        }
    }
    let tracked_dirty = work_flat != head_flat || idx != head_flat;
    let ignore = crate::ignore::Ignore::new(&repo);
    let untracked_files: Vec<String> = workdir::untracked(&repo, &idx, Some(&ignore), true)?
        .into_iter()
        .filter(|p| !p.ends_with('/'))
        .collect();
    if !tracked_dirty && (!o.include_untracked || untracked_files.is_empty()) {
        if !o.quiet {
            cx.out("No local changes to save\n");
        }
        return Ok(());
    }
    let branch = head.branch().unwrap_or("HEAD");
    let head_commit = read_commit(&repo.store, &head_oid)?;
    let stamp = format!(
        "{} {}",
        repo.store.abbreviate(&head_oid, 7)?,
        head_commit.subject()
    );
    let (author, committer) = identities(cx, &repo)?;
    let index_commit = write_commit(
        &repo.store,
        &Commit {
            tree: write_flat(&repo.store, &idx)?,
            parents: vec![head_oid],
            author: author.clone(),
            committer: committer.clone(),
            message: format!("index on {branch}: {stamp}\n"),
        },
    )?;
    let mut parents = vec![head_oid, index_commit];
    if o.include_untracked && !untracked_files.is_empty() {
        let mut untracked_flat = Flat::new();
        for path in &untracked_files {
            if let Some(entry) = workdir::store_entry(&repo, path)? {
                untracked_flat.insert(path.clone(), entry);
            }
        }
        let untracked_commit = write_commit(
            &repo.store,
            &Commit {
                tree: write_flat(&repo.store, &untracked_flat)?,
                parents: Vec::new(),
                author: author.clone(),
                committer: committer.clone(),
                message: format!("untracked files on {branch}: {stamp}\n"),
            },
        )?;
        parents.push(untracked_commit);
    }
    let subject = match &o.message {
        Some(message) => format!("On {branch}: {message}"),
        None => format!("WIP on {branch}: {stamp}"),
    };
    let stash_oid = write_commit(
        &repo.store,
        &Commit {
            tree: write_flat(&repo.store, &work_flat)?,
            parents,
            author,
            committer,
            message: format!("{subject}\n"),
        },
    )?;
    let mut entries = stack(&repo)?;
    entries.insert(
        0,
        StashEntry {
            oid: stash_oid,
            subject: subject.clone(),
        },
    );
    write_stack(&repo, &entries, cx)?;
    // The work tree goes back to HEAD; stashed untracked files go with it.
    let mut idx_now = index::load(&repo)?;
    checkout::reset_hard(&repo, &head_flat, &mut idx_now)?;
    index::save(&repo, &idx_now)?;
    if o.include_untracked {
        for path in &untracked_files {
            workdir::remove_path(&repo, path)?;
        }
    }
    if !o.quiet {
        cx.out(&format!(
            "Saved working directory and index state {subject}\n"
        ));
    }
    Ok(())
}

fn list(cx: &Cx, args: &[String]) -> R<()> {
    if !args.is_empty() {
        return Err(unsupported(
            "stash list",
            crate::args::Tok::Pos(args[0].as_str()),
        ));
    }
    let repo = Repo::discover(cx)?;
    for (at, entry) in stack(&repo)?.iter().enumerate() {
        cx.out(&format!("stash@{{{at}}}: {}\n", entry.subject));
    }
    Ok(())
}

/// The commit a stack position names, with its base (first parent) commit.
fn entry_commit(repo: &Repo, at: usize) -> R<(Oid, Commit)> {
    let entries = stack(repo)?;
    let oid = entries[at].oid;
    let commit = read_commit(&repo.store, &oid)?;
    Ok((oid, commit))
}

fn apply(cx: &Cx, args: &[String], pop: bool) -> R<()> {
    let mut quiet = false;
    let mut spec: Option<String> = None;
    let mut a = Args::new(args);
    while let Some(tok) = a.next() {
        match tok {
            Tok::Short('q') | Tok::Long("quiet", None) => quiet = true,
            Tok::Long("index", None) => {
                return Err(Fail::refuse(
                    "`git stash apply --index` is not in the contract",
                ))
            }
            Tok::Pos(word) => {
                if spec.is_some() {
                    return Err(unsupported("stash apply", tok));
                }
                spec = Some(word.to_string());
            }
            other => return Err(unsupported("stash apply", other)),
        }
    }
    let repo = Repo::discover(cx)?;
    repo.work_tree()?;
    let entries = stack(&repo)?;
    if entries.is_empty() {
        return Err(Fail::fatal("No stash entries found."));
    }
    let at = position(&entries, spec.as_deref())?;
    let (stash_oid, stash_commit) = entry_commit(&repo, at)?;
    let Some(base_oid) = stash_commit.parents.first().copied() else {
        return Err(Fail::fatal("stash commit has no base"));
    };
    let head = head::read(&repo)?;
    let Some(head_oid) = head.oid() else {
        return Err(Fail::fatal("cannot apply a stash on an unborn branch"));
    };
    let head_flat = flat_of(&repo, &head_oid)?;
    let base_flat = flat_of(&repo, &base_oid)?;
    let stash_flat = flat_of(&repo, &stash_oid)?;
    let merged = treemerge::merge_flats(
        &repo,
        &base_flat,
        &head_flat,
        &stash_flat,
        "HEAD",
        &stash_oid.to_string(),
    )?;
    super::refuse_if_trampling_as(
        &repo,
        &head_flat,
        &merged.flat,
        &merged.conflicts,
        super::Trample::Plain,
    )?;
    stage_and_report(cx, &repo, &head, &head_flat, &merged, quiet)?;
    // Untracked files the stash carried come back too.
    if let Some(untracked_oid) = stash_commit.parents.get(2) {
        let untracked_flat = flat_of(&repo, untracked_oid)?;
        for (path, entry) in &untracked_flat {
            match workdir::read_entry(&repo, path)? {
                Some(existing) if &existing != entry => {
                    return Err(Fail::Raw(
                        1,
                        format!(
                            "error: {path} already exists, no checkout\nerror: could not restore untracked files from stash\n"
                        ),
                    ));
                }
                Some(_) => {}
                None => workdir::write_entry(&repo, path, entry)?,
            }
        }
    }
    if !merged.conflicts.is_empty() {
        print_messages(cx, &merged);
        return Err(Fail::Silent(1));
    }
    if pop {
        let mut entries = entries.clone();
        entries.remove(at);
        write_stack(&repo, &entries, cx)?;
        if !quiet {
            cx.out(&format!("Dropped refs/stash@{{{at}}} ({stash_oid})\n"));
        }
    }
    Ok(())
}

/// Apply a settled stash merge to the work tree (never the index), then say where
/// things stand, as `stash apply` does with its long status.
fn stage_and_report(
    cx: &Cx,
    repo: &Repo,
    head: &Head,
    head_flat: &Flat,
    merged: &treemerge::Merged,
    quiet: bool,
) -> R<()> {
    let mut target = merged.flat.clone();
    for conflict in &merged.conflicts {
        target.remove(&conflict.path);
    }
    // An apply lands in the work tree only: the index keeps HEAD's entries, so what
    // the stash carried reads as unstaged change (or as untracked, for a path HEAD
    // never had), exactly as `git stash apply` leaves it.
    let paths: std::collections::BTreeSet<&String> =
        head_flat.keys().chain(target.keys()).collect();
    for path in paths {
        if head_flat.get(path) == target.get(path) {
            continue;
        }
        match target.get(path) {
            Some(entry) => workdir::write_entry(repo, path, entry)?,
            None => workdir::remove_path(repo, path)?,
        }
    }
    let mut idx = index::load(repo)?;
    for conflict in &merged.conflicts {
        let entry = Entry {
            mode: conflict.mode,
            oid: repo
                .store
                .write(crate::store::Kind::Blob, &conflict.bytes)?,
        };
        workdir::write_entry(repo, &conflict.path, &entry)?;
        idx.remove(&conflict.path);
    }
    index::save(repo, &idx)?;
    let mut stages = unmerged::Unmerged::new();
    for conflict in &merged.conflicts {
        stages.insert(conflict.path.clone(), conflict.stages);
    }
    unmerged::save(repo, &stages)?;
    if !quiet {
        let report = crate::status::compute(
            repo,
            head_flat,
            &index::load(repo)?,
            crate::status::Untracked::Normal,
        )?;
        cx.out(&crate::commands::status::long(repo, head, &report, false)?);
    }
    Ok(())
}

fn drop(cx: &Cx, args: &[String]) -> R<()> {
    let mut quiet = false;
    let mut spec: Option<String> = None;
    let mut a = Args::new(args);
    while let Some(tok) = a.next() {
        match tok {
            Tok::Short('q') | Tok::Long("quiet", None) => quiet = true,
            Tok::Pos(word) => spec = Some(word.to_string()),
            other => return Err(unsupported("stash drop", other)),
        }
    }
    let repo = Repo::discover(cx)?;
    let entries = stack(&repo)?;
    if entries.is_empty() {
        return Err(Fail::fatal("No stash entries found."));
    }
    let at = position(&entries, spec.as_deref())?;
    let dropped = entries[at].oid;
    let shown = spec.clone().unwrap_or_else(|| format!("stash@{{{at}}}"));
    let mut entries = entries;
    entries.remove(at);
    write_stack(&repo, &entries, cx)?;
    if !quiet {
        cx.out(&format!("Dropped {shown} ({dropped})\n"));
    }
    Ok(())
}

fn show(cx: &Cx, args: &[String]) -> R<()> {
    let mut name_only = false;
    let mut spec: Option<String> = None;
    let mut a = Args::new(args);
    while let Some(tok) = a.next() {
        match tok {
            Tok::Long("name-only", None) => name_only = true,
            Tok::Long("stat", None) | Tok::Short('p') | Tok::Long("patch", None) => {
                return Err(Fail::refuse(
                    "`git stash show` with a diff format is not in the contract",
                ))
            }
            Tok::Pos(word) => spec = Some(word.to_string()),
            other => return Err(unsupported("stash show", other)),
        }
    }
    let repo = Repo::discover(cx)?;
    let entries = stack(&repo)?;
    if entries.is_empty() {
        return Err(Fail::fatal("No stash entries found."));
    }
    let at = position(&entries, spec.as_deref())?;
    let (_, stash_commit) = entry_commit(&repo, at)?;
    let Some(base_oid) = stash_commit.parents.first().copied() else {
        return Err(Fail::fatal("stash commit has no base"));
    };
    let base_flat = flat_of(&repo, &base_oid)?;
    let stash_flat = crate::tree::flatten(&repo.store, &stash_commit.tree)?;
    if name_only {
        let paths: std::collections::BTreeSet<&String> = base_flat
            .keys()
            .chain(stash_flat.keys())
            .filter(|p| base_flat.get(*p) != stash_flat.get(*p))
            .collect();
        for path in paths {
            cx.out(&format!("{path}\n"));
        }
        return Ok(());
    }
    cx.out(&crate::diffs::stat_between(&repo, &base_flat, &stash_flat)?);
    Ok(())
}
