//! `git status [--porcelain[=v1]] [-s] [-b] [-z] [--untracked-files[=<mode>]]`, and the long form.

use crate::args::{unsupported, Args, Tok};
use crate::cx::Cx;
use crate::fail::{Fail, R};
use crate::head::{self, Head};
use crate::index;
use crate::paths::{relative_to, slash};
use crate::quote::quote_path;
use crate::repo::Repo;
use crate::status::{self, Delta, Status, StatusEntry, Untracked};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Format {
    Long,
    Short,
    Porcelain,
}

pub fn run(cx: &Cx, args: &[String]) -> R<()> {
    let (mut format, mut branch, mut nul) = (Format::Long, false, false);
    let mut mode: Option<Untracked> = None;
    let mut spec_args: Vec<String> = Vec::new();
    let mut a = Args::new(args);
    while let Some(tok) = a.next() {
        match tok {
            Tok::Long("porcelain", None | Some("v1" | "1")) => format = Format::Porcelain,
            Tok::Short('s') | Tok::Long("short", None) => format = Format::Short,
            Tok::Short('b') | Tok::Long("branch", None) => branch = true,
            // Rename detection is on in every format the stub prints; asking for it changes nothing.
            Tok::Long("renames", None) => {}
            Tok::Short('z') => nul = true,
            Tok::Short('u') => {
                mode = Some(parse_mode(a.cluster_rest().filter(|r| !r.is_empty()))?);
            }
            Tok::Long("untracked-files", v) => mode = Some(parse_mode(v)?),
            Tok::Pos(path) => spec_args.push(path.to_string()),
            Tok::DashDash => spec_args.extend(a.rest().iter().map(|s| s.to_string())),
            other => return Err(unsupported("status", other)),
        }
    }
    let repo = Repo::discover(cx)?;
    repo.work_tree()?;
    let mode = match mode {
        Some(m) => m,
        None => configured_mode(&repo)?,
    };
    let idx = index::load(&repo)?;
    let head_flat = head::head_flat(&repo)?;
    let mut report = status::compute(&repo, &head_flat, &idx, mode)?;
    if !spec_args.is_empty() {
        let specs = crate::pathspec::Pathspec::parse(&repo, &spec_args)?;
        // A rename is only shown as one when both sides match; one side alone is
        // an addition (the destination) or a deletion (the source), as git shows it.
        let mut entries = Vec::new();
        for mut entry in report.entries {
            match &entry.from {
                None => {
                    if specs.matches(&entry.path) {
                        entries.push(entry);
                    }
                }
                Some(from) => {
                    let (to_matches, from_matches) =
                        (specs.matches(&entry.path), specs.matches(from));
                    if to_matches && from_matches {
                        entries.push(entry);
                    } else if to_matches {
                        entry.from = None;
                        entry.staged = Some(crate::status::Delta::Added);
                        entries.push(entry);
                    } else if from_matches {
                        entries.push(crate::status::StatusEntry {
                            path: from.clone(),
                            staged: Some(crate::status::Delta::Deleted),
                            unstaged: None,
                            from: None,
                            unmerged: None,
                        });
                    }
                }
            }
        }
        report.entries = entries;
        report
            .untracked
            .retain(|p| specs.matches(p.trim_end_matches('/')));
    }
    let head = head::read(&repo)?;
    if format == Format::Long {
        if mode == Untracked::No {
            return Err(Fail::refuse(
                "`status -uno` in the long format is not in the contract",
            ));
        }
        cx.out(&long(&repo, &head, &report, false)?);
        return Ok(());
    }
    cx.out(&short(
        &repo,
        &head,
        &report,
        format == Format::Short,
        branch,
        nul,
    )?);
    Ok(())
}

fn parse_mode(value: Option<&str>) -> R<Untracked> {
    match value {
        None | Some("all") => Ok(Untracked::All),
        Some("normal") => Ok(Untracked::Normal),
        Some("no") => Ok(Untracked::No),
        Some(other) => Err(Fail::fatal(format!(
            "Invalid untracked files mode '{other}'"
        ))),
    }
}

fn configured_mode(repo: &Repo) -> R<Untracked> {
    match repo.config.string("status.showuntrackedfiles").as_deref() {
        None | Some("normal") => Ok(Untracked::Normal),
        Some(other) => parse_mode(Some(other)),
    }
}

fn shown(repo: &Repo, path: &str, relative: bool) -> String {
    if !relative {
        return path.to_string();
    }
    let Some(work_tree) = repo.work_tree.as_deref() else {
        return path.to_string();
    };
    let dir = path.ends_with('/');
    let rel = relative_to(&work_tree.join(path.trim_end_matches('/')), &repo.cwd);
    let mut text = slash(&rel);
    if dir && !text.ends_with('/') {
        text.push('/');
    }
    if text == "." && dir {
        text = "./".to_string();
    }
    text
}

fn short(
    repo: &Repo,
    head: &Head,
    report: &Status,
    relative: bool,
    branch: bool,
    nul: bool,
) -> R<String> {
    let end = if nul { '\0' } else { '\n' };
    let quote = |p: &str| {
        if nul {
            p.to_string()
        } else {
            quote_path(p, true)
        }
    };
    let mut out = String::new();
    if branch {
        out.push_str(&format!("## {}{end}", branch_header(repo, head)?));
    }
    for e in &report.entries {
        let (x, y) = match e.unmerged {
            Some(code) => code,
            None => (
                e.staged.map_or(' ', Delta::letter),
                e.unstaged.map_or(' ', Delta::letter),
            ),
        };
        let path = quote(&shown(repo, &e.path, relative));
        match &e.from {
            Some(from) if nul => {
                out.push_str(&format!("{x}{y} {path}\0{}\0", shown(repo, from, relative)))
            }
            Some(from) => out.push_str(&format!(
                "{x}{y} {} -> {path}\n",
                quote(&shown(repo, from, relative))
            )),
            None => out.push_str(&format!("{x}{y} {path}{end}")),
        }
    }
    for path in &report.untracked {
        out.push_str(&format!("?? {}{end}", quote(&shown(repo, path, relative))));
    }
    Ok(out)
}

fn branch_header(repo: &Repo, head: &Head) -> R<String> {
    match head {
        Head::Detached(_) => Ok("HEAD (no branch)".to_string()),
        Head::Branch { oid: None, .. } => Ok(format!(
            "No commits yet on {}",
            head.branch().unwrap_or("HEAD")
        )),
        Head::Branch { .. } => {
            let name = head.branch().unwrap_or("HEAD");
            refuse_if_upstream(repo, name)?;
            Ok(name.to_string())
        }
    }
}

fn refuse_if_upstream(repo: &Repo, name: &str) -> R<()> {
    if repo
        .config
        .string(&format!("branch.{name}.merge"))
        .is_some()
    {
        return Err(Fail::refuse(
            "branch tracking information in status is not in the contract (TODO(git-stub-remotes))",
        ));
    }
    Ok(())
}

fn label(delta: Delta) -> &'static str {
    match delta {
        Delta::Added => "new file:   ",
        Delta::Modified => "modified:   ",
        Delta::Deleted => "deleted:    ",
        Delta::TypeChange => "typechange: ",
        Delta::Renamed => "renamed:    ",
    }
}

/// The long format. `committing` words the unborn case as `commit` does.
pub fn long(repo: &Repo, head: &Head, report: &Status, committing: bool) -> R<String> {
    let mut out = match head {
        Head::Branch { oid, .. } => {
            let name = head.branch().unwrap_or("HEAD");
            if oid.is_some() {
                refuse_if_upstream(repo, name)?;
            }
            format!("On branch {name}\n")
        }
        Head::Detached(oid) => format!("HEAD detached at {}\n", repo.store.abbreviate(oid, 7)?),
    };
    let unborn = matches!(head, Head::Branch { oid: None, .. });
    if unborn {
        out.push_str(if committing {
            "\nInitial commit\n\n"
        } else {
            "\nNo commits yet\n\n"
        });
    }
    let staged: Vec<&StatusEntry> = report
        .entries
        .iter()
        .filter(|e| e.staged.is_some())
        .collect();
    let unstaged: Vec<&StatusEntry> = report
        .entries
        .iter()
        .filter(|e| e.unstaged.is_some())
        .collect();
    let conflicts = crate::unmerged::load(repo)?;
    let merging = repo.git_path("MERGE_HEAD").is_file();
    let rebasing = crate::merges::in_rebase(repo);
    if rebasing {
        out.push_str(&rebase_header(repo)?);
    } else if merging && !conflicts.is_empty() {
        out.push_str(
            "You have unmerged paths.\n  (fix conflicts and run \"git commit\")\n  (use \"git merge --abort\" to abort the merge)\n\n",
        );
    } else if merging {
        out.push_str(
            "All conflicts fixed but you are still merging.\n  (use \"git commit\" to conclude merge)\n\n",
        );
    }
    if !conflicts.is_empty() {
        out.push_str("Unmerged paths:\n");
        if rebasing {
            out.push_str("  (use \"git restore --staged <file>...\" to unstage)\n");
        }
        out.push_str("  (use \"git add <file>...\" to mark resolution)\n");
        for (path, stages) in &conflicts {
            out.push_str(&format!(
                "\t{:<17}{}\n",
                stages.label(),
                quote_path(&shown(repo, path, true), false)
            ));
        }
        out.push('\n');
    }
    section_staged(repo, &mut out, &staged, unborn, merging);
    section_unstaged(repo, &mut out, &unstaged);
    if !report.untracked.is_empty() {
        out.push_str("Untracked files:\n  (use \"git add <file>...\" to include in what will be committed)\n");
        for path in &report.untracked {
            out.push_str(&format!(
                "\t{}\n",
                quote_path(&shown(repo, path, true), false)
            ));
        }
        out.push('\n');
    }
    out.push_str(footer(
        &staged,
        &unstaged,
        report,
        unborn,
        !conflicts.is_empty(),
    ));
    Ok(out)
}

fn section_staged(
    repo: &Repo,
    out: &mut String,
    staged: &[&StatusEntry],
    unborn: bool,
    merging: bool,
) {
    if staged.is_empty() {
        return;
    }
    out.push_str("Changes to be committed:\n");
    if merging {
        // Concluding a merge, git omits the unstage hint here.
    } else if unborn {
        out.push_str("  (use \"git rm --cached <file>...\" to unstage)\n");
    } else {
        out.push_str("  (use \"git restore --staged <file>...\" to unstage)\n");
    }
    for e in staged {
        let text = match &e.from {
            Some(from) => format!(
                "{} -> {}",
                shown(repo, from, true),
                shown(repo, &e.path, true)
            ),
            None => shown(repo, &e.path, true),
        };
        let delta = e.staged.unwrap_or(Delta::Modified);
        out.push_str(&format!("\t{}{}\n", label(delta), quote_path(&text, false)));
    }
    out.push('\n');
}

fn section_unstaged(repo: &Repo, out: &mut String, unstaged: &[&StatusEntry]) {
    if unstaged.is_empty() {
        return;
    }
    out.push_str("Changes not staged for commit:\n");
    let any_deleted = unstaged.iter().any(|e| e.unstaged == Some(Delta::Deleted));
    out.push_str(if any_deleted {
        "  (use \"git add/rm <file>...\" to update what will be committed)\n"
    } else {
        "  (use \"git add <file>...\" to update what will be committed)\n"
    });
    out.push_str("  (use \"git restore <file>...\" to discard changes in working directory)\n");
    for e in unstaged {
        let delta = e.unstaged.unwrap_or(Delta::Modified);
        out.push_str(&format!(
            "\t{}{}\n",
            label(delta),
            quote_path(&shown(repo, &e.path, true), false)
        ));
    }
    out.push('\n');
}

fn footer(
    staged: &[&StatusEntry],
    unstaged: &[&StatusEntry],
    report: &Status,
    unborn: bool,
    unmerged: bool,
) -> &'static str {
    if !staged.is_empty() {
        ""
    } else if unmerged || !unstaged.is_empty() {
        "no changes added to commit (use \"git add\" and/or \"git commit -a\")\n"
    } else if !report.untracked.is_empty() {
        "nothing added to commit but untracked files present (use \"git add\" to track)\n"
    } else if unborn {
        "nothing to commit (create/copy files and use \"git add\" to track)\n"
    } else {
        "nothing to commit, working tree clean\n"
    }
}

/// The long-status header of a rebase stopped mid-replay, in git's own words.
fn rebase_header(repo: &Repo) -> R<String> {
    let dir = crate::merges::rebase_dir(repo);
    let read = |name: &str| std::fs::read_to_string(dir.join(name)).unwrap_or_default();
    let onto = read("onto");
    let onto = onto.trim();
    let onto_short = crate::oid::Oid::from_hex(onto)
        .map(|oid| repo.store.abbreviate(&oid, 7))
        .transpose()?
        .unwrap_or_else(|| onto.to_string());
    let mut out = format!("interactive rebase in progress; onto {onto_short}\n");
    let picks = |text: String| -> Vec<(String, String)> {
        text.lines()
            .filter_map(|line| {
                let rest = line.strip_prefix("pick ")?;
                let (oid, subject) = rest.split_once(' ')?;
                let short = crate::oid::Oid::from_hex(oid)
                    .map(|o| {
                        repo.store
                            .abbreviate(&o, 7)
                            .unwrap_or_else(|_| oid.to_string())
                    })
                    .unwrap_or_else(|| oid.to_string());
                Some((short, subject.to_string()))
            })
            .collect()
    };
    let plural = |n: usize| if n == 1 { "" } else { "s" };
    let done = picks(read("done"));
    if !done.is_empty() {
        out.push_str(&format!(
            "Last command done ({} command{} done):\n",
            done.len(),
            plural(done.len())
        ));
        for (short, subject) in &done {
            out.push_str(&format!("   pick {short} {subject}\n"));
        }
    }
    let todo = picks(read("git-rebase-todo"));
    if !todo.is_empty() {
        out.push_str(&format!(
            "Next command to do ({} remaining command{}):\n",
            todo.len(),
            plural(todo.len())
        ));
        for (short, subject) in &todo {
            out.push_str(&format!("   pick {short} {subject}\n"));
        }
        out.push_str("  (use \"git rebase --edit-todo\" to view and edit)\n");
    }
    let branch = read("head-name");
    let branch = branch.trim().trim_start_matches("refs/heads/");
    out.push_str(&format!(
        "You are currently rebasing branch '{branch}' on '{onto_short}'.\n  (fix conflicts and then run \"git rebase --continue\")\n  (use \"git rebase --skip\" to skip this patch)\n  (use \"git rebase --abort\" to check out the original branch)\n\n"
    ));
    Ok(out)
}
