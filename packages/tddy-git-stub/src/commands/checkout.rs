//! `git checkout`: switch branches, create them (`-b`/`-B`), detach, or restore paths. The
//! machinery that moves HEAD and the work tree is shared with `switch`.

use crate::args::{unsupported, Args, Tok};
use crate::checkout::{reset_hard, switch_tree};
use crate::cx::Cx;
use crate::fail::{Fail, R};
use crate::head::{self, Head};
use crate::index;
use crate::oid::Oid;
use crate::pathspec::Pathspec;
use crate::refs::{self, is_valid_branch_name};
use crate::repo::Repo;
use crate::revparse::resolve_commit;
use crate::tree::Flat;
use crate::workdir;
use crate::worktrees;

use super::util::{describe_commit, refuse_if_hooks};

pub(super) enum Target {
    /// An existing local branch.
    Existing(String),
    /// A new branch at `start` (HEAD when `None`); `reset` allows moving one that exists.
    Create {
        name: String,
        start: Option<Oid>,
        reset: bool,
    },
    Detach(Oid),
    /// An unborn branch; `clear` also empties the index and tracked files (`switch --orphan`).
    Orphan {
        name: String,
        clear: bool,
    },
}

pub(super) struct Move {
    pub target: Target,
    pub force: bool,
    pub quiet: bool,
    pub ignore_other_worktrees: bool,
    /// The long "detached HEAD" advice of an implicit `checkout <commit>`.
    pub advice: bool,
}

pub fn run(cx: &Cx, args: &[String]) -> R<()> {
    let p = parse(args)?;
    let repo = Repo::discover(cx)?;
    repo.work_tree()?;
    if let Some(orphan) = &p.orphan {
        let target = Target::Orphan {
            name: orphan.clone(),
            clear: false,
        };
        return perform(
            cx,
            &repo,
            Move {
                target,
                force: p.force,
                quiet: p.quiet,
                ignore_other_worktrees: p.ignore_other_worktrees,
                advice: false,
            },
        );
    }
    if let Some((name, reset)) = &p.create {
        let start = match p.positional.first() {
            Some(spec) => Some(commit(&repo, spec)?),
            None => None,
        };
        let target = Target::Create {
            name: name.clone(),
            start,
            reset: *reset,
        };
        return perform(
            cx,
            &repo,
            Move {
                target,
                force: p.force,
                quiet: p.quiet,
                ignore_other_worktrees: p.ignore_other_worktrees,
                advice: false,
            },
        );
    }
    if p.detach {
        let oid = match p.positional.first() {
            Some(spec) => commit(&repo, spec)?,
            None => head::read(&repo)?
                .oid()
                .ok_or_else(|| Fail::fatal("You are on a branch yet to be born"))?,
        };
        return perform(
            cx,
            &repo,
            Move {
                target: Target::Detach(oid),
                force: p.force,
                quiet: p.quiet,
                ignore_other_worktrees: p.ignore_other_worktrees,
                advice: false,
            },
        );
    }
    switch_or_restore(cx, &repo, &p)
}

#[derive(Default)]
struct Parsed {
    force: bool,
    quiet: bool,
    detach: bool,
    ignore_other_worktrees: bool,
    create: Option<(String, bool)>,
    orphan: Option<String>,
    positional: Vec<String>,
    /// Paths after `--`, when there was a `--`.
    paths: Option<Vec<String>>,
}

fn parse(args: &[String]) -> R<Parsed> {
    let mut p = Parsed::default();
    let mut a = Args::new(args);
    while let Some(tok) = a.next() {
        match tok {
            Tok::Short('q') | Tok::Long("quiet", None) => p.quiet = true,
            Tok::Short('f') | Tok::Long("force", None) => p.force = true,
            Tok::Long("detach", None) => p.detach = true,
            Tok::Long("ignore-other-worktrees", None) => p.ignore_other_worktrees = true,
            Tok::Short('b') => p.create = Some((a.short_value('b')?.to_string(), false)),
            Tok::Short('B') => p.create = Some((a.short_value('B')?.to_string(), true)),
            Tok::Long("orphan", v) => p.orphan = Some(a.long_value("orphan", v)?.to_string()),
            Tok::DashDash => p.paths = Some(Vec::new()),
            Tok::Pos(arg) => match &mut p.paths {
                Some(paths) => paths.push(arg.to_string()),
                None => p.positional.push(arg.to_string()),
            },
            other => return Err(unsupported("checkout", other)),
        }
    }
    Ok(p)
}

fn commit(repo: &Repo, spec: &str) -> R<Oid> {
    resolve_commit(repo, spec)?.ok_or_else(|| Fail::fatal(format!("invalid reference: {spec}")))
}

fn switch_or_restore(cx: &Cx, repo: &Repo, p: &Parsed) -> R<()> {
    let move_to = |target: Target, advice: bool| Move {
        target,
        force: p.force,
        quiet: p.quiet,
        ignore_other_worktrees: p.ignore_other_worktrees,
        advice,
    };
    if let Some(paths) = &p.paths {
        let source = p.positional.first().map(String::as_str);
        return restore_paths(repo, source, paths);
    }
    let Some(first) = p.positional.first() else {
        return Err(Fail::refuse(
            "`git checkout` with no target only reports status",
        ));
    };
    let is_branch = refs::resolve(repo, &format!("refs/heads/{first}"))?.is_some();
    if is_branch && p.positional.len() == 1 {
        return perform(cx, repo, move_to(Target::Existing(first.clone()), false));
    }
    if p.positional.len() == 1 && dwim_remote(repo, first)?.is_some() {
        // Only a remote holds this name: `plan` creates the tracking branch.
        return perform(cx, repo, move_to(Target::Existing(first.clone()), false));
    }
    if let Some(oid) = resolve_commit(repo, first)? {
        if p.positional.len() == 1 {
            return perform(cx, repo, move_to(Target::Detach(oid), true));
        }
        return restore_paths(repo, Some(first), &p.positional[1..]);
    }
    restore_paths(repo, None, &p.positional)
}

/// `checkout [<tree-ish>] -- <paths>`: copy paths from the index (or a commit) into the work tree.
fn restore_paths(repo: &Repo, source: Option<&str>, paths: &[String]) -> R<()> {
    let spec = Pathspec::parse(repo, paths)?;
    let mut idx = index::load(repo)?;
    let from: Flat = match source {
        Some(rev) => head::commit_flat(repo, &commit(repo, rev)?)?,
        None => idx.clone(),
    };
    let selected: Vec<(String, crate::tree::Entry)> = from
        .iter()
        .filter(|(path, _)| spec.matches(path))
        .map(|(p, e)| (p.clone(), *e))
        .collect();
    let names: Vec<&str> = from.keys().map(String::as_str).collect();
    if let Some(raw) = spec.unmatched(&names).first() {
        return Err(Fail::Error(
            1,
            format!("pathspec '{raw}' did not match any file(s) known to git"),
        ));
    }
    for (path, entry) in selected {
        if workdir::read_entry(repo, &path)?.as_ref() != Some(&entry) {
            workdir::write_entry(repo, &path, &entry)?;
        }
        if source.is_some() {
            idx.insert(path, entry);
        }
    }
    index::save(repo, &idx)
}

pub(super) fn perform(cx: &Cx, repo: &Repo, mv: Move) -> R<()> {
    refuse_if_hooks(repo, &["post-checkout"])?;
    let before = head::read(repo)?;
    let mut idx = index::load(repo)?;
    let old_flat = head::head_flat(repo)?;
    let plan = plan(repo, &mv, &before)?;
    let new_flat = match plan.commit {
        Some(oid) => head::commit_flat(repo, &oid)?,
        None if plan.clear => Flat::new(),
        None => old_flat.clone(),
    };
    let same_commit = plan.commit.is_some() && plan.commit == before.oid();
    if mv.force {
        reset_hard(repo, &new_flat, &mut idx)?;
    } else if (plan.commit.is_some() || plan.clear) && !same_commit {
        switch_tree(repo, &old_flat, &new_flat, &mut idx, false)?;
    }
    if let (Some(oid), Some(full)) = (plan.commit, &plan.create_ref) {
        refs::write_direct(repo, full, &oid)?;
    }
    if let Some((branch, remote)) = &plan.track {
        let mut file = crate::config::ConfigFile::load(&repo.common_dir.join("config"))?;
        file.set(
            &crate::config::Key::parse(&format!("branch.{branch}.remote")).unwrap(),
            remote,
        )?;
        file.set(
            &crate::config::Key::parse(&format!("branch.{branch}.merge")).unwrap(),
            &format!("refs/heads/{branch}"),
        )?;
        file.save()?;
    }
    match &plan.head {
        HeadUpdate::Branch(full) => refs::write_symbolic(repo, "HEAD", full)?,
        HeadUpdate::Detach(oid) => head::detach(repo, oid)?,
    }
    index::save(repo, &idx)?;
    report(cx, repo, &mv, &plan, &before, &new_flat, &idx)
}

enum HeadUpdate {
    Branch(String),
    Detach(Oid),
}

struct Plan {
    commit: Option<Oid>,
    head: HeadUpdate,
    create_ref: Option<String>,
    clear: bool,
    message: String,
    /// The commit-describing line `HEAD is now at …` follows.
    detaches: bool,
    /// The move is a branch creation on the commit already checked out: nothing to report.
    quiet_changes: bool,
    /// A DWIM-created branch's upstream: `(branch, remote)` to record in the config.
    track: Option<(String, String)>,
}

/// The one remote-tracking branch named `name`, as `(remote, commit)`: `checkout`'s
/// DWIM. Several remotes holding it is git's ambiguity complaint, not a guess.
fn dwim_remote(repo: &Repo, name: &str) -> R<Option<(String, crate::oid::Oid)>> {
    let mut found: Vec<(String, crate::oid::Oid)> = Vec::new();
    for info in refs::list(repo, "refs/remotes/")? {
        let Some(rest) = info.name.strip_prefix("refs/remotes/") else {
            continue;
        };
        let Some((remote, branch)) = rest.split_once('/') else {
            continue;
        };
        if branch == name {
            found.push((remote.to_string(), info.oid));
        }
    }
    match found.as_slice() {
        [] => Ok(None),
        [(remote, oid)] => Ok(Some((remote.clone(), *oid))),
        _ => Err(Fail::fatal(format!(
            "'{name}' is on several remotes; name the remote-tracking branch to check out"
        ))),
    }
}

fn plan(repo: &Repo, mv: &Move, before: &Head) -> R<Plan> {
    let check_elsewhere = |full: &str, name: &str| -> R<()> {
        if mv.ignore_other_worktrees {
            return Ok(());
        }
        match worktrees::checked_out_elsewhere(repo, full)? {
            Some(path) => Err(Fail::fatal(format!(
                "'{name}' is already used by worktree at '{}'",
                path.display()
            ))),
            None => Ok(()),
        }
    };
    Ok(match &mv.target {
        Target::Existing(name) => {
            let full = format!("refs/heads/{name}");
            // DWIM: a name only a remote holds becomes a local tracking branch.
            let mut track = None;
            let oid = match refs::resolve(repo, &full)? {
                Some(oid) => oid,
                None => match dwim_remote(repo, name)? {
                    Some((remote_name, oid)) => {
                        track = Some((name.clone(), remote_name));
                        oid
                    }
                    None => return Err(Fail::fatal(format!("invalid reference: {name}"))),
                },
            };
            let message = if before.branch() == Some(name.as_str()) {
                format!("Already on '{name}'\n")
            } else if track.is_some() {
                format!("Switched to a new branch '{name}'\n")
            } else {
                check_elsewhere(&full, name)?;
                format!("Switched to branch '{name}'\n")
            };
            let create_ref = track.as_ref().map(|_| full.clone());
            Plan {
                commit: Some(oid),
                head: HeadUpdate::Branch(full),
                create_ref,
                clear: false,
                message,
                detaches: false,
                quiet_changes: false,
                track,
            }
        }
        Target::Create { name, start, reset } => {
            create_plan(repo, before, name, *start, *reset, &check_elsewhere)?
        }
        Target::Detach(oid) => Plan {
            commit: Some(*oid),
            head: HeadUpdate::Detach(*oid),
            create_ref: None,
            clear: false,
            message: String::new(),
            detaches: true,
            quiet_changes: false,
            track: None,
        },
        Target::Orphan { name, clear } => {
            let full = format!("refs/heads/{name}");
            if !is_valid_branch_name(name) {
                return Err(Fail::fatal(format!("'{name}' is not a valid branch name")));
            }
            if refs::resolve(repo, &full)?.is_some() {
                return Err(Fail::fatal(format!(
                    "a branch named '{name}' already exists"
                )));
            }
            Plan {
                commit: None,
                head: HeadUpdate::Branch(full),
                create_ref: None,
                clear: *clear,
                message: format!("Switched to a new branch '{name}'\n"),
                detaches: false,
                quiet_changes: true,
                track: None,
            }
        }
    })
}

fn create_plan(
    repo: &Repo,
    before: &Head,
    name: &str,
    start: Option<Oid>,
    reset: bool,
    check_elsewhere: &dyn Fn(&str, &str) -> R<()>,
) -> R<Plan> {
    if !is_valid_branch_name(name) {
        return Err(Fail::fatal(format!("'{name}' is not a valid branch name")));
    }
    let full = format!("refs/heads/{name}");
    let exists = refs::resolve(repo, &full)?.is_some();
    if exists && !reset {
        return Err(Fail::fatal(format!(
            "a branch named '{name}' already exists"
        )));
    }
    if exists && before.branch() != Some(name) {
        if let Some(path) = worktrees::checked_out_elsewhere(repo, &full)? {
            return Err(Fail::fatal(format!(
                "cannot force update the branch '{name}' used by worktree at '{}'",
                path.display()
            )));
        }
        check_elsewhere(&full, name)?;
    }
    let tip = start.or(before.oid());
    let message = match (exists, before.branch() == Some(name)) {
        (false, _) => format!("Switched to a new branch '{name}'\n"),
        (true, true) => format!("Reset branch '{name}'\n"),
        (true, false) => format!("Switched to and reset branch '{name}'\n"),
    };
    Ok(Plan {
        quiet_changes: !exists && tip == before.oid(),
        commit: tip,
        head: HeadUpdate::Branch(full.clone()),
        create_ref: tip.map(|_| full),
        clear: false,
        message,
        detaches: false,
        track: None,
    })
}

fn report(
    cx: &Cx,
    repo: &Repo,
    mv: &Move,
    plan: &Plan,
    before: &Head,
    new_flat: &Flat,
    idx: &Flat,
) -> R<()> {
    if mv.quiet {
        return Ok(());
    }
    if let (Head::Detached(old), true) = (before, plan.commit != before.oid() || !plan.detaches) {
        if Some(*old) != plan.commit {
            cx.err(&format!(
                "Previous HEAD position was {}\n",
                describe_commit(repo, old)?
            ));
        }
    }
    if !mv.force && !plan.quiet_changes && plan.commit.is_some() {
        cx.out(&local_changes(repo, new_flat, idx)?);
    }
    if plan.detaches {
        if mv.advice {
            cx.err(DETACHED_ADVICE);
        }
        if let Some(oid) = plan.commit {
            cx.err(&format!(
                "HEAD is now at {}\n",
                describe_commit(repo, &oid)?
            ));
        }
    } else {
        cx.err(&plan.message);
    }
    Ok(())
}

const DETACHED_ADVICE: &str = "Note: switching to a commit.\n\nYou are in 'detached HEAD' state. You can look around, make experimental\nchanges and commit them, and you can discard any commits you make in this\nstate without impacting any branches by switching back to a branch.\n\nIf you want to create a new branch to retain commits you create, you may\ndo so (now or later) by using -c with the switch command. Example:\n\n  git switch -c <new-branch-name>\n\nOr undo this operation with:\n\n  git switch -\n\nTurn off this advice by setting config variable advice.detachedHead to false\n\n";

/// `M\tpath` lines for what still differs from the commit just checked out.
fn local_changes(repo: &Repo, tree: &Flat, idx: &Flat) -> R<String> {
    let mut paths: Vec<&String> = tree.keys().chain(idx.keys()).collect();
    paths.sort();
    paths.dedup();
    let mut out = String::new();
    for path in paths {
        let letter = match (tree.get(path), idx.get(path)) {
            (Some(_), None) => 'D',
            (None, Some(_)) => 'A',
            (Some(t), Some(_)) => match workdir::read_entry(repo, path)? {
                None => 'D',
                Some(w) if &w != t => 'M',
                Some(_) => continue,
            },
            (None, None) => continue,
        };
        out.push_str(&format!("{letter}\t{path}\n"));
    }
    Ok(out)
}
