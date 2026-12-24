//! Merges, rebases and stashes (`#bazel-rust-2` 16/19): `merge`, `merge-tree`, `rebase`,
//! `stash`. Built on the diff node's tree diff and three-way content merge; the behaviour
//! is the one the goldens record from real git (`record-goldens.sh`), never git's source.

mod rebase;
mod stash;
mod treemerge;

use std::fs;
use std::path::PathBuf;

use crate::checkout;
use crate::commit::{read_commit, write_commit, Commit};
use crate::cx::Cx;
use crate::fail::{Fail, R};
use crate::head;
use crate::ident::{self, Role, Signature};
use crate::index;
use crate::oid::Oid;
use crate::repo::Repo;
use crate::revparse::{dwim_ref, resolve_commit};
use crate::tree::{flatten, write_flat, Flat};
use crate::unmerged::{self, Unmerged};
use crate::workdir;
use crate::Subcommand;

pub(crate) fn run_cx(sub: Subcommand, cx: &Cx, args: &[String]) -> R<()> {
    match sub {
        Subcommand::Merge => merge(cx, args),
        Subcommand::MergeTree => merge_tree(cx, args),
        Subcommand::Rebase => rebase::run(cx, args),
        Subcommand::Stash => stash::run(cx, args),
        _ => unreachable!("commands::run routes only merge-family subcommands here"),
    }
}

/// The flat tree of one commit.
pub(crate) fn flat_of(repo: &Repo, commit: &Oid) -> R<Flat> {
    flatten(&repo.store, &read_commit(&repo.store, commit)?.tree)
}

/// An identity pair for a commit this invocation authors.
pub(crate) fn identities(cx: &Cx, repo: &Repo) -> R<(Signature, Signature)> {
    Ok((
        ident::signature(cx, &repo.config, Role::Author)?,
        ident::signature(cx, &repo.config, Role::Committer)?,
    ))
}

/// Write a commit with the invocation's committer identity and return its id.
pub(crate) fn make_commit(
    cx: &Cx,
    repo: &Repo,
    tree: Oid,
    parents: Vec<Oid>,
    author: Signature,
    message: String,
) -> R<Oid> {
    let committer = ident::signature(cx, &repo.config, Role::Committer)?;
    write_commit(
        &repo.store,
        &Commit {
            tree,
            parents,
            author,
            committer,
            message,
        },
    )
}

/// Put `oid` in the file `name` inside the git directory (MERGE_HEAD and friends).
pub(crate) fn write_state(repo: &Repo, name: &str, text: &str) -> R<()> {
    let path = repo.git_path(name);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    crate::store::write_atomically(&path, text.as_bytes())?;
    Ok(())
}

pub(crate) fn read_state(repo: &Repo, name: &str) -> Option<String> {
    fs::read_to_string(repo.git_path(name)).ok()
}

pub(crate) fn remove_state(repo: &Repo, name: &str) -> R<()> {
    match fs::remove_file(repo.git_path(name)) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e.into()),
    }
}

/// Forget a concluded or aborted merge: its three state files and the conflict stages.
pub(crate) fn clear_merge_state(repo: &Repo) -> R<()> {
    remove_state(repo, "MERGE_HEAD")?;
    remove_state(repo, "MERGE_MSG")?;
    remove_state(repo, "MERGE_MODE")?;
    unmerged::clear(repo)
}

/// Commit `target` resolves from `spec`, or git's own complaint.
pub(crate) fn commit_of(repo: &Repo, spec: &str) -> R<Oid> {
    resolve_commit(repo, spec)?.ok_or_else(|| {
        Fail::fatal(format!(
            "{spec}: not a commit, not a branch, not HEAD — nothing to work with"
        ))
    })
}

/// How git names what is being merged, for `Merge branch …` and the marker label:
/// the branch or remote-tracking name when the spelling names one, else the spelling.
pub(crate) fn merged_name(repo: &Repo, spec: &str) -> R<(String, bool)> {
    if let Some((full, _)) = dwim_ref(repo, spec)? {
        if let Some(short) = full.strip_prefix("refs/heads/") {
            return Ok((short.to_string(), false));
        }
        if let Some(short) = full.strip_prefix("refs/remotes/") {
            return Ok((short.to_string(), true));
        }
    }
    Ok((spec.to_string(), false))
}

/// The default merge message's first line for `spec`.
fn merge_subject(repo: &Repo, spec: &str) -> R<String> {
    let (name, remote) = merged_name(repo, spec)?;
    Ok(match dwim_ref(repo, spec)?.map(|(full, _)| full) {
        Some(full) if full.starts_with("refs/tags/") => {
            format!("Merge tag '{}'", full.trim_start_matches("refs/tags/"))
        }
        _ if remote => format!("Merge remote-tracking branch '{name}'"),
        _ if merged_is_local_branch(repo, spec)? => format!("Merge branch '{name}'"),
        _ => format!("Merge commit '{spec}'"),
    })
}

fn merged_is_local_branch(repo: &Repo, spec: &str) -> R<bool> {
    Ok(dwim_ref(repo, spec)?.is_some_and(|(full, _)| full.starts_with("refs/heads/")))
}

/// Stage a finished three-way merge into the work tree and index: settled paths move from
/// `head_flat` to `merged`, conflicted paths land as marker files with their stages
/// recorded and no index entry, and everything else (staged or dirty local work on paths
/// the merge does not touch) stays exactly as it was.
pub(crate) fn stage_merge(
    repo: &Repo,
    head_flat: &Flat,
    merged: &treemerge::Merged,
) -> R<Unmerged> {
    let mut idx = index::load(repo)?;
    let mut target = merged.flat.clone();
    let mut stages = Unmerged::new();
    for conflict in &merged.conflicts {
        target.remove(&conflict.path);
        stages.insert(conflict.path.clone(), conflict.stages);
    }
    checkout::switch_tree(repo, head_flat, &target, &mut idx, false)?;
    for conflict in &merged.conflicts {
        // `switch_tree` leaves a conflicted path at its old content; the markers replace it.
        let entry = crate::tree::Entry {
            mode: conflict.mode,
            oid: repo
                .store
                .write(crate::store::Kind::Blob, &conflict.bytes)?,
        };
        workdir::write_entry(repo, &conflict.path, &entry)?;
        idx.remove(&conflict.path);
    }
    index::save(repo, &idx)?;
    unmerged::save(repo, &stages)?;
    Ok(stages)
}

/// Refuse, the way git refuses a merge that would trample local work: paths the merge
/// changes whose staged or unstaged state differs from HEAD, and untracked files it
/// would create over. `verb` is `merge` or `stash them before you merge` wording owner.
/// How a trample refusal ends: `merge` adds its strategy line and exits 2, a stash
/// apply just aborts with exit 1.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Trample {
    Merge,
    Plain,
}

pub(crate) fn refuse_if_trampling(
    repo: &Repo,
    head_flat: &Flat,
    settled: &Flat,
    conflicts: &[treemerge::Conflict],
) -> R<()> {
    refuse_if_trampling_as(repo, head_flat, settled, conflicts, Trample::Merge)
}

pub(crate) fn refuse_if_trampling_as(
    repo: &Repo,
    head_flat: &Flat,
    settled: &Flat,
    conflicts: &[treemerge::Conflict],
    style: Trample,
) -> R<()> {
    let idx = index::load(repo)?;
    let mut changed: Vec<&String> = Vec::new();
    let mut paths: std::collections::BTreeSet<&String> = head_flat
        .keys()
        .chain(settled.keys())
        .chain(conflicts.iter().map(|c| &c.path))
        .collect();
    paths.extend(idx.keys());
    // Only paths the merge itself touches can be trampled.
    let touches = |path: &String| {
        head_flat.get(path) != settled.get(path) || conflicts.iter().any(|c| &c.path == path)
    };
    let mut untracked_hits = Vec::new();
    for path in paths {
        if !touches(path) {
            continue;
        }
        let staged_dirty = idx.get(path) != head_flat.get(path);
        let on_disk = workdir::read_entry(repo, path)?;
        let tracked_before = head_flat.contains_key(path) || idx.contains_key(path);
        if !tracked_before {
            if on_disk.is_some() && settled.contains_key(path) {
                untracked_hits.push(path.clone());
            }
            continue;
        }
        if staged_dirty || on_disk.as_ref() != idx.get(path) {
            changed.push(path);
        }
    }
    let (code, trailer) = match style {
        Trample::Merge => (2, "Merge with strategy ort failed.\n"),
        Trample::Plain => (1, ""),
    };
    if !changed.is_empty() {
        let list: String = changed.iter().map(|p| format!("\t{p}\n")).collect();
        return Err(Fail::Raw(
            code,
            format!(
                "error: Your local changes to the following files would be overwritten by merge:\n{list}Please commit your changes or stash them before you merge.\nAborting\n{trailer}"
            ),
        ));
    }
    if !untracked_hits.is_empty() {
        let list: String = untracked_hits.iter().map(|p| format!("\t{p}\n")).collect();
        return Err(Fail::Raw(
            code,
            format!(
                "error: The following untracked working tree files would be overwritten by merge:\n{list}Please move or remove them before you merge.\nAborting\n{trailer}"
            ),
        ));
    }
    Ok(())
}

/// Print the merge machinery's progress lines (`Auto-merging …`, `CONFLICT …`).
pub(crate) fn print_messages(cx: &Cx, merged: &treemerge::Merged) {
    for (_, line) in &merged.messages {
        cx.out(&format!("{line}\n"));
    }
}

/// The path the rebase state lives in.
pub(crate) fn rebase_dir(repo: &Repo) -> PathBuf {
    repo.git_path("rebase-merge")
}

pub(crate) fn in_rebase(repo: &Repo) -> bool {
    rebase_dir(repo).is_dir() || repo.git_path("rebase-apply").is_dir()
}

pub(crate) fn remove_dir(path: &std::path::Path) -> R<()> {
    match fs::remove_dir_all(path) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e.into()),
    }
}

// ---------------------------------------------------------------------------
// `git merge`
// ---------------------------------------------------------------------------

struct MergeOptions {
    quiet: bool,
    no_ff: bool,
    ff_only: bool,
    allow_unrelated: bool,
    edit: bool,
    messages: Vec<String>,
    abort: bool,
    quit: bool,
    cont: bool,
    spec: Option<String>,
}

fn parse_merge(args: &[String]) -> R<MergeOptions> {
    use crate::args::{unsupported, Args, Tok};
    let mut o = MergeOptions {
        quiet: false,
        no_ff: false,
        ff_only: false,
        allow_unrelated: false,
        edit: false,
        messages: Vec::new(),
        abort: false,
        quit: false,
        cont: false,
        spec: None,
    };
    let mut a = Args::new(args);
    while let Some(tok) = a.next() {
        match tok {
            Tok::Short('q') | Tok::Long("quiet", None) => o.quiet = true,
            Tok::Long("no-ff", None) => o.no_ff = true,
            Tok::Long("ff", None) => {}
            Tok::Long("ff-only", None) => o.ff_only = true,
            Tok::Long("no-edit", None) => o.edit = false,
            Tok::Long("edit", None) => o.edit = true,
            Tok::Long("allow-unrelated-histories", None) => o.allow_unrelated = true,
            Tok::Short('m') => o.messages.push(a.short_value('m')?.to_string()),
            Tok::Long("message", v) => o.messages.push(a.long_value("message", v)?.to_string()),
            Tok::Long("abort", None) => o.abort = true,
            Tok::Long("quit", None) => o.quit = true,
            Tok::Long("continue", None) => o.cont = true,
            Tok::Pos(spec) => {
                if o.spec.is_some() {
                    return Err(Fail::refuse(
                        "merging more than one commit (octopus) is not in the contract",
                    ));
                }
                o.spec = Some(spec.to_string());
            }
            Tok::DashDash => {
                for rest in a.rest() {
                    if o.spec.is_some() {
                        return Err(Fail::refuse(
                            "merging more than one commit (octopus) is not in the contract",
                        ));
                    }
                    o.spec = Some(rest.to_string());
                }
            }
            other => return Err(unsupported("merge", other)),
        }
    }
    Ok(o)
}

fn merge(cx: &Cx, args: &[String]) -> R<()> {
    let opts = parse_merge(args)?;
    let repo = Repo::discover(cx)?;
    repo.work_tree()?;
    let merging = read_state(&repo, "MERGE_HEAD");
    if opts.abort {
        let Some(_) = merging else {
            return Err(Fail::fatal(
                "There is no merge to abort (MERGE_HEAD missing).",
            ));
        };
        let mut idx = index::load(&repo)?;
        let head_flat = head::head_flat(&repo)?;
        checkout::reset_hard(&repo, &head_flat, &mut idx)?;
        index::save(&repo, &idx)?;
        clear_merge_state(&repo)?;
        return Ok(());
    }
    if opts.quit {
        remove_state(&repo, "MERGE_HEAD")?;
        remove_state(&repo, "MERGE_MSG")?;
        remove_state(&repo, "MERGE_MODE")?;
        return Ok(());
    }
    if opts.cont {
        let Some(merge_head) = merging else {
            return Err(Fail::fatal("There is no merge to continue."));
        };
        return conclude_merge(cx, &repo, &merge_head, None);
    }
    if merging.is_some() {
        return Err(Fail::fatal(
            "You have not concluded your merge (MERGE_HEAD exists).",
        ));
    }
    let Some(spec) = &opts.spec else {
        return Err(Fail::Usage(
            "usage: git merge [<options>] [<commit>]".into(),
        ));
    };
    if opts.edit && opts.messages.is_empty() {
        return Err(Fail::refuse(
            "`git merge --edit` would open an editor, which the stub does not start",
        ));
    }
    let head = head::read(&repo)?;
    let Some(current) = head.oid() else {
        return Err(Fail::fatal(
            "cannot merge into a branch that has no commits yet",
        ));
    };
    let target = commit_of(&repo, spec)?;
    let (their_label, _) = merged_name(&repo, spec)?;
    let store = &repo.store;
    if target == current || crate::walk::is_ancestor(&repo, &target, &current)? {
        if !opts.quiet {
            cx.out("Already up to date.\n");
        }
        return Ok(());
    }
    let head_flat = flat_of(&repo, &current)?;
    write_state(&repo, "ORIG_HEAD", &format!("{current}\n"))?;
    if crate::walk::is_ancestor(&repo, &current, &target)? {
        // Fast-forward, unless --no-ff asks for a merge commit anyway.
        if !opts.no_ff {
            let target_flat = flat_of(&repo, &target)?;
            refuse_if_trampling(&repo, &head_flat, &target_flat, &[])?;
            let mut idx = index::load(&repo)?;
            checkout::switch_tree(&repo, &head_flat, &target_flat, &mut idx, false)?;
            index::save(&repo, &idx)?;
            unmerged::clear(&repo)?;
            crate::commands::util::advance_head(&repo, &target)?;
            if !opts.quiet {
                cx.out(&format!(
                    "Updating {}..{}\nFast-forward\n",
                    store.abbreviate(&current, 7)?,
                    store.abbreviate(&target, 7)?
                ));
                cx.out(&crate::diffs::stat_between(
                    &repo,
                    &head_flat,
                    &target_flat,
                )?);
            }
            return Ok(());
        }
    } else if opts.ff_only {
        return Err(Fail::fatal("Not possible to fast-forward, aborting."));
    }
    // A real three-way merge.
    let bases = crate::diffs::merge_base::best_common_all(&repo, &[current, target])?;
    let base_flat = match bases.first() {
        Some(base) => flat_of(&repo, base)?,
        None => {
            if !opts.allow_unrelated {
                return Err(Fail::fatal("refusing to merge unrelated histories"));
            }
            Flat::new()
        }
    };
    let target_flat = flat_of(&repo, &target)?;
    let merged = treemerge::merge_flats(
        &repo,
        &base_flat,
        &head_flat,
        &target_flat,
        "HEAD",
        &their_label,
    )?;
    refuse_if_trampling(&repo, &head_flat, &merged.flat, &merged.conflicts)?;
    let default_subject = merge_subject(&repo, spec)?;
    let message = match &opts.messages[..] {
        [] => format!("{default_subject}\n"),
        given => crate::commit::clean_message(&given.join("\n\n")),
    };
    let mut merge_msg = message.clone();
    if !merged.conflicts.is_empty() {
        merge_msg.push_str("\n# Conflicts:\n");
        for conflict in &merged.conflicts {
            merge_msg.push_str(&format!("#\t{}\n", conflict.path));
        }
    }
    write_state(&repo, "MERGE_HEAD", &format!("{target}\n"))?;
    write_state(&repo, "MERGE_MSG", &merge_msg)?;
    write_state(&repo, "MERGE_MODE", if opts.no_ff { "no-ff" } else { "" })?;
    stage_merge(&repo, &head_flat, &merged)?;
    print_messages(cx, &merged);
    if !merged.conflicts.is_empty() {
        cx.out("Automatic merge failed; fix conflicts and then commit the result.\n");
        return Err(Fail::Silent(1));
    }
    // Clean: the merge commit lands at once.
    let tree = write_flat(store, &merged.flat)?;
    let (author, _) = identities(cx, &repo)?;
    let oid = make_commit(cx, &repo, tree, vec![current, target], author, message)?;
    crate::commands::util::advance_head(&repo, &oid)?;
    clear_merge_state(&repo)?;
    if !opts.quiet {
        cx.out("Merge made by the 'ort' strategy.\n");
        cx.out(&crate::diffs::stat_between(
            &repo,
            &head_flat,
            &merged.flat,
        )?);
    }
    Ok(())
}

/// `merge --continue`: commit what the user staged to resolve the conflicts.
fn conclude_merge(cx: &Cx, repo: &Repo, merge_head: &str, message: Option<String>) -> R<()> {
    let target =
        Oid::from_hex(merge_head.trim()).ok_or_else(|| Fail::fatal("MERGE_HEAD corrupt"))?;
    let conflicts = unmerged::load(repo)?;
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
    let head = head::read(repo)?;
    let Some(current) = head.oid() else {
        return Err(Fail::fatal("cannot conclude a merge on an unborn branch"));
    };
    let message = match message {
        Some(message) => crate::commit::clean_message(&message),
        None => read_state(repo, "MERGE_MSG")
            .map(|text| crate::commit::clean_message(&text))
            .unwrap_or_default(),
    };
    if message.is_empty() {
        return Err(Fail::Raw(
            1,
            "Aborting commit due to empty commit message.\n".to_string(),
        ));
    }
    let idx = index::load(repo)?;
    let tree = write_flat(&repo.store, &idx)?;
    let (author, _) = identities(cx, repo)?;
    let oid = make_commit(cx, repo, tree, vec![current, target], author, message)?;
    crate::commands::util::advance_head(repo, &oid)?;
    clear_merge_state(repo)?;
    Ok(())
}

// ---------------------------------------------------------------------------
// `git merge-tree --write-tree`
// ---------------------------------------------------------------------------

fn merge_tree(cx: &Cx, args: &[String]) -> R<()> {
    use crate::args::{unsupported, Args, Tok};
    let mut write_tree = false;
    let mut name_only = false;
    let mut nul = false;
    let mut allow_unrelated = false;
    let mut merge_base: Option<String> = None;
    let mut revs: Vec<String> = Vec::new();
    let mut a = Args::new(args);
    while let Some(tok) = a.next() {
        match tok {
            Tok::Long("write-tree", None) => write_tree = true,
            Tok::Long("name-only", None) => name_only = true,
            Tok::Short('z') => nul = true,
            Tok::Long("allow-unrelated-histories", None) => allow_unrelated = true,
            Tok::Long("merge-base", v) => {
                merge_base = Some(a.long_value("merge-base", v)?.to_string())
            }
            Tok::Pos(rev) => revs.push(rev.to_string()),
            Tok::DashDash => revs.extend(a.rest().iter().map(|s| s.to_string())),
            other => return Err(unsupported("merge-tree", other)),
        }
    }
    if !write_tree {
        return Err(Fail::refuse(
            "`git merge-tree` without `--write-tree` (the trivial merge) is not in the contract",
        ));
    }
    if nul && !name_only {
        return Err(Fail::refuse(
            "`git merge-tree -z` without `--name-only` is not in the contract",
        ));
    }
    let [ours_spec, theirs_spec] = revs.as_slice() else {
        return Err(Fail::Usage(
            "usage: git merge-tree --write-tree [<options>] <branch1> <branch2>".into(),
        ));
    };
    let repo = Repo::discover(cx)?;
    let ours = commit_of(&repo, ours_spec)?;
    let theirs = commit_of(&repo, theirs_spec)?;
    let base_flat = match &merge_base {
        Some(spec) => flat_of(&repo, &commit_of(&repo, spec)?)?,
        None => {
            let bases = crate::diffs::merge_base::best_common_all(&repo, &[ours, theirs])?;
            match bases.first() {
                Some(base) => flat_of(&repo, base)?,
                None => {
                    if !allow_unrelated {
                        return Err(Fail::fatal("refusing to merge unrelated histories"));
                    }
                    Flat::new()
                }
            }
        }
    };
    let merged = treemerge::merge_flats(
        &repo,
        &base_flat,
        &flat_of(&repo, &ours)?,
        &flat_of(&repo, &theirs)?,
        ours_spec,
        theirs_spec,
    )?;
    let tree = write_flat(&repo.store, &merged.flat)?;
    let conflicted = !merged.conflicts.is_empty();
    if nul {
        let mut out = format!("{tree}\0");
        if conflicted {
            for conflict in &merged.conflicts {
                out.push_str(&format!("{}\0", conflict.path));
            }
            out.push('\0');
            // The message section: one record per message, as real git lays it out.
            let path_of = |line: &str| {
                merged
                    .conflicts
                    .iter()
                    .find(|c| line.ends_with(&c.path))
                    .map(|c| c.path.clone())
                    .unwrap_or_default()
            };
            for (group, line) in &merged.messages {
                out.push_str(&format!("1\0{}\0{group}\0{line}\n\0", path_of(line)));
            }
        }
        cx.out(&out);
    } else {
        let mut out = format!("{tree}\n");
        if conflicted {
            if name_only {
                for conflict in &merged.conflicts {
                    out.push_str(&format!("{}\n", conflict.path));
                }
            } else {
                for conflict in &merged.conflicts {
                    for (stage, entry) in conflict.stages.entries() {
                        out.push_str(&format!(
                            "{:06o} {} {stage}\t{}\n",
                            entry.mode, entry.oid, conflict.path
                        ));
                    }
                }
            }
            out.push('\n');
            for (_, line) in &merged.messages {
                out.push_str(&format!("{line}\n"));
            }
        }
        cx.out(&out);
    }
    if conflicted {
        return Err(Fail::Silent(1));
    }
    Ok(())
}
