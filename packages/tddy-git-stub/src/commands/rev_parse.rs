//! `git rev-parse`: revisions to ids, and the questions about where the repository is.

use std::path::Path;

use crate::args::{unsupported, Args, Tok};
use crate::cx::Cx;
use crate::fail::{Fail, R};
use crate::head::{self, Head};
use crate::paths::{relative_to, slash};
use crate::repo::Repo;
use crate::revparse::{dwim_ref, resolve, shorten_ref, split_upstream, upstream_tracking};

struct Options {
    absolute: bool,
    short: Option<usize>,
    verify: bool,
    quiet: bool,
    abbrev_ref: bool,
    symbolic_full_name: bool,
}

pub fn run(cx: &Cx, args: &[String]) -> R<()> {
    let repo = Repo::discover(cx)?;
    let mut opts = Options {
        absolute: false,
        short: None,
        verify: false,
        quiet: false,
        abbrev_ref: false,
        symbolic_full_name: false,
    };
    let mut revs: Vec<&str> = Vec::new();
    let mut a = Args::new(args);
    while let Some(tok) = a.next() {
        match tok {
            Tok::Long("path-format", v) => match a.long_value("path-format", v)? {
                "absolute" => opts.absolute = true,
                "relative" => opts.absolute = false,
                other => {
                    return Err(Fail::fatal(format!(
                        "unknown argument to --path-format: {other}"
                    )))
                }
            },
            Tok::Long("short", None) => opts.short = Some(7),
            Tok::Long("short", Some(n)) => opts.short = Some(parse_len(n)?),
            Tok::Long("verify", None) => opts.verify = true,
            Tok::Short('q') | Tok::Long("quiet", None) => opts.quiet = true,
            Tok::Long("abbrev-ref", None) => opts.abbrev_ref = true,
            Tok::Long("symbolic-full-name", None) => opts.symbolic_full_name = true,
            Tok::Long(name, None) if is_query(name) => query(cx, &repo, name, &opts, &mut a)?,
            Tok::Pos(rev) => revs.push(rev),
            other => return Err(unsupported("rev-parse", other)),
        }
    }
    if opts.verify {
        return verify(cx, &repo, &revs, &opts);
    }
    for rev in revs {
        print_rev(cx, &repo, rev, &opts)?;
    }
    Ok(())
}

fn parse_len(text: &str) -> R<usize> {
    let n: usize = text
        .parse()
        .map_err(|_| Fail::fatal(format!("bad abbreviation length '{text}'")))?;
    Ok(n.clamp(4, 40))
}

fn is_query(name: &str) -> bool {
    matches!(
        name,
        "git-dir"
            | "git-common-dir"
            | "absolute-git-dir"
            | "show-toplevel"
            | "show-prefix"
            | "show-cdup"
            | "is-inside-work-tree"
            | "is-inside-git-dir"
            | "is-bare-repository"
            | "is-shallow-repository"
            | "git-path"
    )
}

fn display_path(opts: &Options, repo: &Repo, path: &Path) -> String {
    if opts.absolute {
        path.display().to_string()
    } else {
        slash(&relative_to(path, &repo.cwd))
    }
}

fn query(cx: &Cx, repo: &Repo, name: &str, opts: &Options, a: &mut Args) -> R<()> {
    let line = match name {
        "git-dir" => git_dir_text(repo, opts),
        "absolute-git-dir" => repo.git_dir.display().to_string(),
        "git-common-dir" => {
            if repo.is_linked_worktree() || opts.absolute {
                repo.common_dir.display().to_string()
            } else {
                display_path(opts, repo, &repo.common_dir)
            }
        }
        "git-path" => {
            let rest = a.rest();
            let [path] = rest.as_slice() else {
                return Err(Fail::fatal("--git-path requires an argument"));
            };
            let full = repo.git_path(path);
            if repo.is_linked_worktree() || opts.absolute {
                full.display().to_string()
            } else {
                display_path(opts, repo, &full)
            }
        }
        "show-toplevel" => repo.work_tree()?.display().to_string(),
        "show-prefix" => repo.prefix().unwrap_or_default(),
        "show-cdup" => {
            let depth = repo.prefix().unwrap_or_default().matches('/').count();
            "../".repeat(depth)
        }
        "is-inside-work-tree" => (repo.prefix().is_some() && !inside_git_dir(repo)).to_string(),
        "is-inside-git-dir" => inside_git_dir(repo).to_string(),
        "is-bare-repository" => repo.is_bare().to_string(),
        _ => "false".to_string(),
    };
    cx.out(&format!("{line}\n"));
    Ok(())
}

fn inside_git_dir(repo: &Repo) -> bool {
    repo.cwd.starts_with(&repo.git_dir) || repo.cwd.starts_with(&repo.common_dir)
}

fn git_dir_text(repo: &Repo, opts: &Options) -> String {
    if opts.absolute || repo.is_linked_worktree() {
        return repo.git_dir.display().to_string();
    }
    let at_top = repo.prefix().is_some_and(|p| p.is_empty());
    if repo.is_bare() && repo.cwd == repo.git_dir {
        return ".".to_string();
    }
    if at_top {
        return ".git".to_string();
    }
    repo.git_dir.display().to_string()
}

fn verify(cx: &Cx, repo: &Repo, revs: &[&str], opts: &Options) -> R<()> {
    let fail = |quiet: bool| {
        if quiet {
            Fail::Silent(1)
        } else {
            Fail::fatal("Needed a single revision")
        }
    };
    let [rev] = revs else {
        return Err(fail(opts.quiet));
    };
    let Some(oid) = resolve(repo, rev)? else {
        return Err(fail(opts.quiet));
    };
    let text = match opts.short {
        Some(n) => repo.store.abbreviate(&oid, n)?,
        None => oid.hex(),
    };
    cx.out(&format!("{text}\n"));
    Ok(())
}

fn print_rev(cx: &Cx, repo: &Repo, rev: &str, opts: &Options) -> R<()> {
    if rev.starts_with('^') {
        return Err(Fail::refuse("negated revisions are not in the contract"));
    }
    if opts.abbrev_ref || opts.symbolic_full_name {
        return print_ref_name(cx, repo, rev, opts);
    }
    match resolve(repo, rev)? {
        Some(oid) => {
            let text = match opts.short {
                Some(n) => repo.store.abbreviate(&oid, n)?,
                None => oid.hex(),
            };
            cx.out(&format!("{text}\n"));
            Ok(())
        }
        None => match split_upstream(rev) {
            Some(branch) => Err(no_upstream(repo, Some(branch).filter(|b| !b.is_empty()))?),
            None => Err(unknown_revision(cx, rev)),
        },
    }
}

fn unknown_revision(cx: &Cx, rev: &str) -> Fail {
    cx.out(&format!("{rev}\n"));
    Fail::Raw(
        128,
        format!("fatal: ambiguous argument '{rev}': unknown revision or path not in the working tree.\nUse '--' to separate paths from revisions, like this:\n'git <command> [<revision>...] -- [<file>...]'\n"),
    )
}

fn print_ref_name(cx: &Cx, repo: &Repo, rev: &str, opts: &Options) -> R<()> {
    let full = if rev == "HEAD" || rev == "@" {
        match head::read(repo)? {
            Head::Branch { name, .. } => Some(name),
            Head::Detached(_) => None,
        }
    } else if let Some(branch) = split_upstream(rev) {
        let branch = if branch.is_empty() {
            None
        } else {
            Some(branch)
        };
        match upstream_tracking(repo, branch)? {
            Some((full, _)) => Some(full),
            // git says so on stderr and prints nothing: unlike an unknown revision, the
            // argument is not echoed to stdout.
            None => return Err(no_upstream(repo, branch)?),
        }
    } else {
        dwim_ref(repo, rev)?.map(|(name, _)| name)
    };
    let text = match (full, rev) {
        // With both flags, `--abbrev-ref` wins: git answers `origin/feat/work`, not the
        // full `refs/remotes/origin/feat/work` (probed against real git).
        (Some(full), _) if opts.abbrev_ref => shorten_ref(repo, &full)?,
        (Some(full), _) if opts.symbolic_full_name => full,
        (Some(full), _) => shorten_ref(repo, &full)?,
        (None, "HEAD" | "@") if opts.abbrev_ref => "HEAD".to_string(),
        (None, _) if opts.symbolic_full_name => return Ok(()),
        (None, _) => return Err(unknown_revision(cx, rev)),
    };
    cx.out(&format!("{text}\n"));
    Ok(())
}

/// `fatal: no upstream configured for branch '<name>'` — git's answer to an upstream form on a
/// branch that tracks nothing.
fn no_upstream(repo: &Repo, branch: Option<&str>) -> R<Fail> {
    let name = match branch {
        Some(name) => Some(name.to_string()),
        None => head::read(repo)?.branch().map(str::to_string),
    };
    Ok(match name {
        Some(name) => Fail::fatal(format!("no upstream configured for branch '{name}'")),
        None => Fail::fatal("HEAD does not point to a branch".to_string()),
    })
}
