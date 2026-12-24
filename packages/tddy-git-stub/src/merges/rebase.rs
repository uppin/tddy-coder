//! `git rebase`: replay a branch's commits onto another base, three-way per commit,
//! stopping where real git stops. The state lives in `.git/rebase-merge/` under the
//! names git itself uses (`head-name`, `orig-head`, `onto`, `done`, `git-rebase-todo`,
//! `msgnum`, `end`, `stopped-sha`, `message`, `author-script`), so the rest of the
//! workspace reads a stopped rebase exactly as it reads git's.

use std::fs;

use crate::args::{unsupported, Args, Tok};
use crate::checkout;
use crate::commit::read_commit;
use crate::cx::Cx;
use crate::fail::{Fail, R};
use crate::head::{self, Head};
use crate::index;
use crate::oid::Oid;
use crate::repo::Repo;
use crate::tree::{write_flat, Flat};
use crate::unmerged;
use crate::workdir;

use super::{
    commit_of, flat_of, make_commit, print_messages, rebase_dir, remove_dir, stage_merge,
    treemerge, write_state,
};

struct Options {
    quiet: bool,
    onto: Option<String>,
    abort: bool,
    cont: bool,
    skip: bool,
    show_current_patch: bool,
    positional: Vec<String>,
}

fn parse(args: &[String]) -> R<Options> {
    let mut o = Options {
        quiet: false,
        onto: None,
        abort: false,
        cont: false,
        skip: false,
        show_current_patch: false,
        positional: Vec::new(),
    };
    let mut a = Args::new(args);
    while let Some(tok) = a.next() {
        match tok {
            Tok::Short('q') | Tok::Long("quiet", None) => o.quiet = true,
            Tok::Long("onto", v) => o.onto = Some(a.long_value("onto", v)?.to_string()),
            Tok::Long("abort", None) => o.abort = true,
            Tok::Long("continue", None) => o.cont = true,
            Tok::Long("skip", None) => o.skip = true,
            Tok::Long("show-current-patch", None) => o.show_current_patch = true,
            Tok::Pos(spec) => o.positional.push(spec.to_string()),
            Tok::DashDash => o.positional.extend(a.rest().iter().map(|s| s.to_string())),
            other => return Err(unsupported("rebase", other)),
        }
    }
    if o.positional.len() > 2 {
        return Err(Fail::Usage(
            "usage: git rebase --onto <newbase> <upstream> [<branch>]".into(),
        ));
    }
    Ok(o)
}

/// One `pick` line's worth of work.
#[derive(Clone)]
struct Pick {
    oid: Oid,
    subject: String,
}

fn pick_line(repo: &Repo, oid: &Oid) -> R<String> {
    let commit = read_commit(&repo.store, oid)?;
    Ok(format!("pick {oid} {}", commit.subject()))
}

fn parse_picks(text: &str) -> Vec<Pick> {
    text.lines()
        .filter_map(|line| {
            let rest = line.strip_prefix("pick ")?;
            let (oid, subject) = rest.split_once(' ')?;
            Some(Pick {
                oid: Oid::from_hex(oid)?,
                subject: subject.to_string(),
            })
        })
        .collect()
}

fn join_lines(lines: Vec<String>) -> String {
    let mut out = String::new();
    for line in lines {
        out.push_str(&line);
        out.push('\n');
    }
    out
}

pub fn run(cx: &Cx, args: &[String]) -> R<()> {
    let opts = parse(args)?;
    let repo = Repo::discover(cx)?;
    repo.work_tree()?;
    let dir = rebase_dir(&repo);
    if opts.show_current_patch {
        return show_current_patch(cx, &repo);
    }
    if dir.is_dir() {
        if opts.abort {
            return abort(&repo);
        }
        if opts.cont {
            return resume(cx, &repo, false);
        }
        if opts.skip {
            return resume(cx, &repo, true);
        }
        return Err(Fail::fatal(
            "It seems that there is a rebase-merge in progress. If you are currently \
             rebasing, run `git rebase --continue`; to give up, `git rebase --abort`.",
        ));
    }
    if opts.abort || opts.cont || opts.skip {
        return Err(Fail::fatal("No rebase in progress?"));
    }
    start(cx, &repo, &opts)
}

fn show_current_patch(cx: &Cx, repo: &Repo) -> R<()> {
    let dir = rebase_dir(repo);
    let Some(stopped) = fs::read_to_string(dir.join("stopped-sha"))
        .ok()
        .and_then(|text| Oid::from_hex(text.trim()))
    else {
        return Err(Fail::fatal("No rebase in progress?"));
    };
    crate::commands::log::run_show(cx, &[stopped.to_string()])
}

/// What a finished or aborted rebase leaves behind must go: state, stages, REBASE_HEAD.
fn clear_rebase_state(repo: &Repo) -> R<()> {
    remove_dir(&rebase_dir(repo))?;
    super::remove_state(repo, "REBASE_HEAD")?;
    unmerged::clear(repo)
}

fn attach_head(repo: &Repo, head_name: &str) -> R<()> {
    crate::store::write_atomically(
        &repo.git_dir.join("HEAD"),
        format!("ref: {head_name}\n").as_bytes(),
    )?;
    Ok(())
}

fn abort(repo: &Repo) -> R<()> {
    let dir = rebase_dir(repo);
    let orig = fs::read_to_string(dir.join("orig-head"))
        .ok()
        .and_then(|text| Oid::from_hex(text.trim()))
        .ok_or_else(|| Fail::fatal("rebase-merge/orig-head corrupt"))?;
    let head_name = fs::read_to_string(dir.join("head-name"))
        .unwrap_or_default()
        .trim()
        .to_string();
    let orig_flat = flat_of(repo, &orig)?;
    let mut idx = index::load(repo)?;
    checkout::reset_hard(repo, &orig_flat, &mut idx)?;
    index::save(repo, &idx)?;
    if head_name.starts_with("refs/") {
        attach_head(repo, &head_name)?;
    } else {
        head::detach(repo, &orig)?;
    }
    clear_rebase_state(repo)
}

/// The state of a replay in flight, persisted between a stop and `--continue`.
struct State {
    head_name: String,
    orig: Oid,
    onto: Oid,
    total: usize,
}

fn persist_state(
    repo: &Repo,
    state: &State,
    done: &[Pick],
    todo: &[Pick],
    stopped: &Pick,
) -> R<()> {
    let dir = rebase_dir(repo);
    fs::create_dir_all(&dir)?;
    let write = |name: &str, text: String| -> R<()> {
        crate::store::write_atomically(&dir.join(name), text.as_bytes())?;
        Ok(())
    };
    write("head-name", format!("{}\n", state.head_name))?;
    write("orig-head", format!("{}\n", state.orig))?;
    write("onto", format!("{}\n", state.onto))?;
    write(
        "done",
        join_lines(
            done.iter()
                .map(|p| pick_line(repo, &p.oid))
                .collect::<R<Vec<_>>>()?,
        ),
    )?;
    write(
        "git-rebase-todo",
        join_lines(
            todo.iter()
                .map(|p| pick_line(repo, &p.oid))
                .collect::<R<Vec<_>>>()?,
        ),
    )?;
    write("msgnum", format!("{}\n", done.len() + 1))?;
    write("end", format!("{}\n", state.total))?;
    write("stopped-sha", format!("{}\n", stopped.oid))?;
    let stopped_commit = read_commit(&repo.store, &stopped.oid)?;
    write("message", stopped_commit.message.clone())?;
    let author = &stopped_commit.author;
    write(
        "author-script",
        format!(
            "GIT_AUTHOR_NAME='{}'\nGIT_AUTHOR_EMAIL='{}'\nGIT_AUTHOR_DATE='@{} {}'\n",
            author.name.replace('\'', "'\\''"),
            author.email,
            author.when.unix,
            author.when.tz
        ),
    )?;
    write("interactive", String::new())?;
    write_state(repo, "REBASE_HEAD", &format!("{}\n", stopped.oid))?;
    Ok(())
}

fn load_state(repo: &Repo) -> R<(State, Vec<Pick>, Vec<Pick>, Pick)> {
    let dir = rebase_dir(repo);
    let read = |name: &str| -> R<String> {
        fs::read_to_string(dir.join(name))
            .map_err(|_| Fail::fatal(format!("rebase-merge/{name} missing")))
    };
    let state = State {
        head_name: read("head-name")?.trim().to_string(),
        orig: Oid::from_hex(read("orig-head")?.trim())
            .ok_or_else(|| Fail::fatal("rebase-merge/orig-head corrupt"))?,
        onto: Oid::from_hex(read("onto")?.trim())
            .ok_or_else(|| Fail::fatal("rebase-merge/onto corrupt"))?,
        total: read("end")?.trim().parse().unwrap_or(0),
    };
    let done = parse_picks(&read("done").unwrap_or_default());
    let todo = parse_picks(&read("git-rebase-todo").unwrap_or_default());
    let stopped_text = read("stopped-sha")?;
    let stopped_oid = Oid::from_hex(stopped_text.trim())
        .ok_or_else(|| Fail::fatal("rebase-merge/stopped-sha corrupt"))?;
    let stopped = Pick {
        oid: stopped_oid,
        subject: read_commit(&repo.store, &stopped_oid)?.subject(),
    };
    Ok((state, done, todo, stopped))
}

fn start(cx: &Cx, repo: &Repo, opts: &Options) -> R<()> {
    let head = head::read(repo)?;
    let (upstream_spec, branch_arg) = match (opts.onto.as_ref(), &opts.positional[..]) {
        (Some(_), [upstream, branch]) => (upstream.clone(), Some(branch.clone())),
        (Some(_), [upstream]) => (upstream.clone(), None),
        (Some(onto), []) => (onto.clone(), None),
        (None, [upstream, branch]) => (upstream.clone(), Some(branch.clone())),
        (None, [upstream]) => (upstream.clone(), None),
        (None, []) => {
            return Err(Fail::Usage(
                "usage: git rebase [<options>] [<upstream> [<branch>]]".into(),
            ))
        }
        _ => {
            return Err(Fail::Usage(
                "usage: git rebase --onto <newbase> <upstream> [<branch>]".into(),
            ))
        }
    };
    let onto_spec = opts.onto.clone().unwrap_or_else(|| upstream_spec.clone());
    let onto = commit_of(repo, &onto_spec)?;
    let upstream = commit_of(repo, &upstream_spec)?;
    let (head_name, tip) = match &branch_arg {
        Some(branch) => crate::revparse::dwim_ref(repo, branch)?
            .ok_or_else(|| Fail::fatal(format!("no such branch: '{branch}'")))?,
        None => match &head {
            Head::Branch { name, oid } => (
                name.clone(),
                oid.ok_or_else(|| Fail::fatal("cannot rebase an unborn branch"))?,
            ),
            Head::Detached(oid) => ("HEAD".to_string(), *oid),
        },
    };
    // A rebase refuses a dirty work tree, judged against the current HEAD.
    if let Some(current) = head.oid() {
        refuse_dirty(repo, &current)?;
    }
    let replay = replay_set(repo, &tip, &upstream)?;
    if replay.is_empty() && crate::walk::is_ancestor(repo, &onto, &tip)? {
        let name = head_name.trim_start_matches("refs/heads/");
        cx.out(&format!("Current branch {name} is up to date.\n"));
        return Ok(());
    }
    write_state(repo, "ORIG_HEAD", &format!("{tip}\n"))?;
    if !head_matches(repo, &head_name, &tip) {
        // Rebasing another branch starts by checking it out.
        let now_flat = head::head_flat(repo)?;
        let tip_flat = flat_of(repo, &tip)?;
        let mut idx = index::load(repo)?;
        checkout::switch_tree(repo, &now_flat, &tip_flat, &mut idx, false)?;
        index::save(repo, &idx)?;
        if head_name.starts_with("refs/") {
            attach_head(repo, &head_name)?;
        }
    }
    // Detach at the new base and replay.
    head::detach(repo, &onto)?;
    let onto_flat = flat_of(repo, &onto)?;
    let mut idx = index::load(repo)?;
    checkout::reset_hard(repo, &onto_flat, &mut idx)?;
    index::save(repo, &idx)?;
    let state = State {
        head_name: head_name.clone(),
        orig: tip,
        onto,
        total: replay.len(),
    };
    replay_from(cx, repo, &state, replay, Vec::new(), opts.quiet)
}

fn head_matches(repo: &Repo, head_name: &str, tip: &Oid) -> bool {
    match head::read(repo) {
        Ok(head) => {
            head.oid() == Some(*tip)
                && head_name
                    == match &head {
                        Head::Branch { name, .. } => name.clone(),
                        Head::Detached(_) => "HEAD".to_string(),
                    }
        }
        Err(_) => false,
    }
}

/// `ancestors(tip) − ancestors(upstream)`, oldest first, merge commits flattened away
/// (their changes arrive through their descendants, as a default rebase does).
fn replay_set(repo: &Repo, tip: &Oid, upstream: &Oid) -> R<Vec<Pick>> {
    let walked = crate::walk::walk(repo, &[*tip], &[*upstream], false)?;
    let mut picks: Vec<Pick> = Vec::new();
    for (oid, commit) in walked {
        if commit.parents.len() > 1 {
            continue;
        }
        picks.push(Pick {
            oid,
            subject: commit.subject(),
        });
    }
    picks.reverse();
    Ok(picks)
}

/// Replay `picks` from the work tree's current HEAD, stopping at the first conflict.
/// `done` holds the picks already settled by earlier calls (a `--continue` chain).
fn replay_from(
    cx: &Cx,
    repo: &Repo,
    state: &State,
    picks: Vec<Pick>,
    mut done: Vec<Pick>,
    quiet: bool,
) -> R<()> {
    for (offset, pick) in picks.iter().enumerate() {
        match apply_pick(cx, repo, pick)? {
            PickOutcome::Applied => done.push(pick.clone()),
            PickOutcome::Empty => {}
            PickOutcome::Conflict(merged) => {
                let todo: Vec<Pick> = picks[offset + 1..].to_vec();
                persist_state(repo, state, &done, &todo, pick)?;
                print_messages(cx, &merged);
                cx.err(&format!(
                    "error: could not apply {}... {}\nhint: Resolve all conflicts manually, mark them as resolved with\nhint: \"git add/rm <conflicted_files>\", then run \"git rebase --continue\".\nhint: You can instead skip this commit: run \"git rebase --skip\".\nhint: To abort and get back to the state before \"git rebase\", run \"git rebase --abort\".\nCould not apply {}... {}\n",
                    repo.store.abbreviate(&pick.oid, 7)?,
                    pick.subject,
                    repo.store.abbreviate(&pick.oid, 7)?,
                    pick.subject
                ));
                return Err(Fail::Silent(1));
            }
        }
    }
    finish(cx, repo, state, quiet)
}

/// Move the branch to where the replay landed and report it, as git does.
fn finish(cx: &Cx, repo: &Repo, state: &State, quiet: bool) -> R<()> {
    let head = head::read(repo)?;
    let Some(final_oid) = head.oid() else {
        return Err(Fail::fatal("the replay ended on an unborn HEAD"));
    };
    if state.head_name.starts_with("refs/") {
        crate::refs::write_direct(repo, &state.head_name, &final_oid)?;
        attach_head(repo, &state.head_name)?;
    }
    clear_rebase_state(repo)?;
    if !quiet {
        cx.err(&format!(
            "Successfully rebased and updated {}.\n",
            state.head_name
        ));
    }
    Ok(())
}

enum PickOutcome {
    Applied,
    Empty,
    Conflict(treemerge::Merged),
}

/// Three-way one commit onto HEAD: its first parent's tree is the base, its own tree
/// theirs. A clean pick becomes a commit with the pick's author and message.
fn apply_pick(cx: &Cx, repo: &Repo, pick: &Pick) -> R<PickOutcome> {
    let commit = read_commit(&repo.store, &pick.oid)?;
    let base_flat = match commit.parents.first() {
        Some(parent) => flat_of(repo, parent)?,
        None => Flat::new(),
    };
    let head = head::read(repo)?;
    let Some(head_oid) = head.oid() else {
        return Err(Fail::fatal("cannot rebase onto an unborn HEAD"));
    };
    let ours_flat = flat_of(repo, &head_oid)?;
    let theirs_flat = flat_of(repo, &pick.oid)?;
    let their_label = format!(
        "{} ({})",
        repo.store.abbreviate(&pick.oid, 7)?,
        pick.subject
    );
    let merged = treemerge::merge_flats(
        repo,
        &base_flat,
        &ours_flat,
        &theirs_flat,
        "HEAD",
        &their_label,
    )?;
    if !merged.conflicts.is_empty() {
        stage_merge(repo, &ours_flat, &merged)?;
        return Ok(PickOutcome::Conflict(merged));
    }
    if merged.flat == ours_flat {
        return Ok(PickOutcome::Empty);
    }
    let mut idx = index::load(repo)?;
    checkout::switch_tree(repo, &ours_flat, &merged.flat, &mut idx, false)?;
    index::save(repo, &idx)?;
    let tree = write_flat(&repo.store, &merged.flat)?;
    let oid = make_commit(
        cx,
        repo,
        tree,
        vec![head_oid],
        commit.author.clone(),
        commit.message.clone(),
    )?;
    head::detach(repo, &oid)?;
    Ok(PickOutcome::Applied)
}

/// `--continue` / `--skip`: settle the stopped pick, then replay what remains.
fn resume(cx: &Cx, repo: &Repo, skip: bool) -> R<()> {
    let (state, mut done, todo, stopped) = load_state(repo)?;
    if !skip {
        if !unmerged::load(repo)?.is_empty() {
            return Err(Fail::Raw(
                1,
                "error: could not apply because you have unmerged files\nhint: Fix them up in the work tree, and then use 'git add/rm <file>'\nhint: as appropriate to mark resolution and make a commit.\n".to_string(),
            ));
        }
        // The resolution the user staged becomes the stopped pick's commit, with its
        // own author and message, unless it came out empty.
        let head = head::read(repo)?;
        let Some(head_oid) = head.oid() else {
            return Err(Fail::fatal("cannot continue a rebase on an unborn HEAD"));
        };
        let idx = index::load(repo)?;
        let head_flat = flat_of(repo, &head_oid)?;
        if idx != head_flat {
            let commit = read_commit(&repo.store, &stopped.oid)?;
            let tree = write_flat(&repo.store, &idx)?;
            let oid = make_commit(
                cx,
                repo,
                tree,
                vec![head_oid],
                commit.author.clone(),
                commit.message.clone(),
            )?;
            head::detach(repo, &oid)?;
            cx.out(&format!(
                "[detached HEAD {}] {}\n",
                repo.store.abbreviate(&oid, 7)?,
                commit.subject()
            ));
            let changes = crate::stat::changes(repo, &head_flat, &idx)?;
            cx.out(&crate::stat::render_shortstat(repo, &changes)?);
        }
        done.push(stopped.clone());
    } else {
        // Dropping the pick: the work tree goes back to HEAD, stages forgotten.
        let head_flat = head::head_flat(repo)?;
        let mut idx = index::load(repo)?;
        checkout::reset_hard(repo, &head_flat, &mut idx)?;
        index::save(repo, &idx)?;
        unmerged::clear(repo)?;
    }
    replay_from(cx, repo, &state, todo, done, false)
}

/// A rebase refuses a dirty work tree, as git does: staged first, then unstaged.
fn refuse_dirty(repo: &Repo, head_oid: &Oid) -> R<()> {
    let idx = index::load(repo)?;
    let head_flat = flat_of(repo, head_oid)?;
    if idx != head_flat {
        return Err(Fail::Raw(
            1,
            "error: cannot rebase: Your index contains uncommitted changes.\nerror: Please commit or stash them.\n".to_string(),
        ));
    }
    for (path, entry) in &idx {
        if workdir::read_entry(repo, path)?.as_ref() != Some(entry) {
            return Err(Fail::Raw(
                1,
                "error: cannot rebase: You have unstaged changes.\nerror: Please commit or stash them.\n".to_string(),
            ));
        }
    }
    Ok(())
}
