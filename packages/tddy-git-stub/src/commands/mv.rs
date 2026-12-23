//! `git mv [-f] [-v] <source>… <destination>`

use std::fs;
use std::path::Path;

use crate::args::{unsupported, Args, Tok};
use crate::cx::Cx;
use crate::fail::{Fail, R};
use crate::index;
use crate::paths::{normalize, slash};
use crate::repo::Repo;

pub fn run(cx: &Cx, args: &[String]) -> R<()> {
    let (mut force, mut verbose) = (false, false);
    let mut positional: Vec<&str> = Vec::new();
    let mut a = Args::new(args);
    while let Some(tok) = a.next() {
        match tok {
            Tok::Short('f') | Tok::Long("force", None) => force = true,
            Tok::Short('v') | Tok::Long("verbose", None) => verbose = true,
            Tok::DashDash => {}
            Tok::Pos(p) => positional.push(p),
            other => return Err(unsupported("mv", other)),
        }
    }
    let repo = Repo::discover(cx)?;
    let work_tree = repo.work_tree()?.to_path_buf();
    let Some((destination, sources)) = positional.split_last().filter(|(_, s)| !s.is_empty())
    else {
        return Err(Fail::Usage(
            "git mv [<options>] <source>... <destination>".into(),
        ));
    };
    let rel = |arg: &str| -> R<String> {
        let abs = normalize(&repo.cwd.join(arg));
        let inside = abs.strip_prefix(&work_tree).map_err(|_| {
            Fail::fatal(format!(
                "{arg}: '{arg}' is outside repository at '{}'",
                work_tree.display()
            ))
        })?;
        Ok(slash(inside))
    };
    let dest = rel(destination)?;
    let dest_is_dir = work_tree.join(&dest).is_dir();
    if sources.len() > 1 && !dest_is_dir {
        return Err(Fail::fatal(format!(
            "destination '{destination}' is not a directory"
        )));
    }
    let mut idx = index::load(&repo)?;
    for source in sources {
        let from = rel(source)?;
        let to = if dest_is_dir {
            format!("{dest}/{}", from.rsplit('/').next().unwrap_or(&from))
        } else {
            dest.clone()
        };
        let tracked: Vec<String> = idx
            .keys()
            .filter(|p| **p == from || p.starts_with(&format!("{from}/")))
            .cloned()
            .collect();
        let bad =
            |why: &str| Fail::fatal(format!("{why}, source={source}, destination={destination}"));
        if tracked.is_empty() || !work_tree.join(&from).exists() {
            return Err(bad("bad source"));
        }
        if work_tree.join(&to).exists() && !force {
            return Err(bad("destination exists"));
        }
        move_on_disk(&work_tree, &from, &to)?;
        for old in tracked {
            if let Some(entry) = idx.remove(&old) {
                idx.insert(format!("{to}{}", &old[from.len()..]), entry);
            }
        }
        if verbose {
            cx.out(&format!("Renaming {from} to {to}\n"));
        }
    }
    index::save(&repo, &idx)
}

fn move_on_disk(work_tree: &Path, from: &str, to: &str) -> R<()> {
    let target = work_tree.join(to);
    if target.parent().is_some_and(|p| !p.is_dir()) {
        return Err(Fail::fatal(format!(
            "renaming '{from}' failed: No such file or directory"
        )));
    }
    if target.is_file() {
        fs::remove_file(&target)?;
    }
    fs::rename(work_tree.join(from), target)?;
    Ok(())
}
