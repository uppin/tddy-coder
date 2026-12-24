//! `git update-index --add --remove -z --stdin`: refresh the index from the work tree
//! for the paths on stdin. The range puller seeds a scratch index through it (`GIT_INDEX_FILE`)
//! before `apply --3way`; every other form is refused.

use crate::args::{unsupported, Args, Tok};
use crate::cx::Cx;
use crate::fail::{Fail, R};
use crate::index;
use crate::repo::Repo;
use crate::workdir;

pub fn run(cx: &Cx, args: &[String]) -> R<()> {
    let (mut add, mut remove, mut nul, mut stdin) = (false, false, false, false);
    let mut paths: Vec<String> = Vec::new();
    let mut a = Args::new(args);
    while let Some(tok) = a.next() {
        match tok {
            Tok::Long("add", None) => add = true,
            Tok::Long("remove", None) => remove = true,
            Tok::Short('z') => nul = true,
            Tok::Long("stdin", None) => stdin = true,
            Tok::Pos(path) => paths.push(path.to_string()),
            Tok::DashDash => paths.extend(a.rest().iter().map(|s| s.to_string())),
            other => return Err(unsupported("update-index", other)),
        }
    }
    if !(add && remove && nul && stdin && paths.is_empty()) {
        return Err(Fail::refuse(
            "only `git update-index --add --remove -z --stdin` is in the contract",
        ));
    }
    let repo = Repo::discover(cx)?;
    repo.work_tree()?;
    let raw = cx.stdin();
    let mut index = index::load(&repo)?;
    for part in raw.split(|b| *b == 0) {
        if part.is_empty() {
            continue;
        }
        let path = String::from_utf8_lossy(part).into_owned();
        let rel = root_relative(&repo, &path)?;
        if repo.work_tree()?.join(&rel).is_dir() {
            return Err(Fail::refuse(format!(
                "directory `{path}` on stdin is not in the contract"
            )));
        }
        match workdir::store_entry(&repo, &rel)? {
            Some(entry) => {
                index.insert(rel, entry);
            }
            None => {
                index.remove(&rel);
            }
        }
    }
    index::save(&repo, &index)?;
    Ok(())
}

/// `path` (written relative to the working directory) as the work tree's top sees it.
fn root_relative(repo: &Repo, path: &str) -> R<String> {
    let work_tree = repo.work_tree()?;
    let absolute = if std::path::Path::new(path).is_absolute() {
        crate::paths::normalize(std::path::Path::new(path))
    } else {
        crate::paths::normalize(&repo.cwd.join(path))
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
