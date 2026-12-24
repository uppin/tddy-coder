//! `git check-ignore`: which paths the ignore rules exclude. Tracked paths are never
//! ignored; the rest echo back as they were written.

use std::path::Path;

use crate::args::{unsupported, Args, Tok};
use crate::cx::Cx;
use crate::fail::{Fail, R};
use crate::ignore::Ignore;
use crate::index;
use crate::paths::normalize;
use crate::repo::Repo;

pub fn run(cx: &Cx, args: &[String]) -> R<()> {
    let (mut quiet, mut stdin, mut nul) = (false, false, false);
    let mut paths: Vec<String> = Vec::new();
    let mut a = Args::new(args);
    while let Some(tok) = a.next() {
        match tok {
            Tok::Short('q') | Tok::Long("quiet", None) => quiet = true,
            Tok::Long("stdin", None) => stdin = true,
            Tok::Short('z') => nul = true,
            Tok::Pos(path) => paths.push(path.to_string()),
            Tok::DashDash => paths.extend(a.rest().iter().map(|s| s.to_string())),
            other => return Err(unsupported("check-ignore", other)),
        }
    }
    if stdin && !paths.is_empty() {
        return Err(Fail::refuse("paths with `--stdin` are not in the contract"));
    }
    if stdin {
        let raw = cx.stdin();
        if nul {
            paths.extend(split_nul(&raw));
        } else {
            paths.extend(split_lines(&raw));
        }
    }
    if paths.is_empty() {
        // No pathnames at all is a usage error; an empty stdin simply matches nothing.
        return Err(match stdin {
            true => Fail::Silent(1),
            false => Fail::Usage("usage: git check-ignore [<options>] <pathname>...".into()),
        });
    }
    let repo = Repo::discover(cx)?;
    let work_tree = repo.work_tree()?.to_path_buf();
    let index = index::load(&repo)?;
    let ignore = Ignore::new(&repo);
    let mut matched = false;
    for path in &paths {
        let rel = root_relative(&repo, &work_tree, path)?;
        if index.contains_key(&rel) {
            continue;
        }
        let is_dir = std::fs::symlink_metadata(work_tree.join(&rel)).is_ok_and(|m| m.is_dir());
        if ignore.is_ignored(&rel, is_dir) {
            matched = true;
            if !quiet {
                cx.out_bytes(&echo(path, nul));
            }
        }
    }
    match matched {
        true => Ok(()),
        // One is git's exit status when no path is ignored, and matches an empty stdin.
        false => Err(Fail::Silent(1)),
    }
}

/// `path` (written relative to the working directory) as the work tree's top sees it.
fn root_relative(repo: &Repo, work_tree: &Path, path: &str) -> R<String> {
    let absolute = if Path::new(path).is_absolute() {
        normalize(Path::new(path))
    } else {
        normalize(&repo.cwd.join(path))
    };
    absolute
        .strip_prefix(work_tree)
        .map(crate::paths::slash)
        .map_err(|_| {
            Fail::fatal(format!(
                "'{path}' is outside repository at '{}'",
                work_tree.display()
            ))
        })
}

/// The path echoed back as it was written (the `./` prefix survives), terminated.
fn echo(path: &str, nul: bool) -> Vec<u8> {
    let mut bytes = path.as_bytes().to_vec();
    bytes.push(if nul { 0 } else { b'\n' });
    bytes
}

fn split_nul(raw: &[u8]) -> Vec<String> {
    raw.split(|b| *b == 0)
        .filter(|part| !part.is_empty())
        .map(|part| String::from_utf8_lossy(part).into_owned())
        .collect()
}

fn split_lines(raw: &[u8]) -> Vec<String> {
    String::from_utf8_lossy(raw)
        .lines()
        .map(|line| line.strip_suffix('\r').unwrap_or(line))
        .filter(|line| !line.is_empty())
        .map(str::to_string)
        .collect()
}
