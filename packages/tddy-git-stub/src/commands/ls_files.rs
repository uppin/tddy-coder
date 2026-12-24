//! `git ls-files [-c] [-s] [-u] [-m] [-d] [-o] [--exclude-standard] [-z] [--] [<pathspec>…]`

use crate::args::{unsupported, Args, Tok};
use crate::cx::Cx;
use crate::fail::{Fail, R};
use crate::ignore::Ignore;
use crate::index;
use crate::pathspec::Pathspec;
use crate::quote::quote_path;
use crate::repo::Repo;
use crate::workdir;

#[derive(Default)]
struct Options {
    cached: bool,
    stage: bool,
    unmerged: bool,
    modified: bool,
    deleted: bool,
    others: bool,
    exclude_standard: bool,
    nul: bool,
    error_unmatch: bool,
    exclude_from: Vec<String>,
}

pub fn run(cx: &Cx, args: &[String]) -> R<()> {
    let mut o = Options::default();
    let mut specs: Vec<String> = Vec::new();
    let mut a = Args::new(args);
    while let Some(tok) = a.next() {
        match tok {
            Tok::Short('c') | Tok::Long("cached", None) => o.cached = true,
            Tok::Short('s') | Tok::Long("stage", None) => o.stage = true,
            Tok::Short('u') | Tok::Long("unmerged", None) => o.unmerged = true,
            Tok::Short('m') | Tok::Long("modified", None) => o.modified = true,
            Tok::Short('d') | Tok::Long("deleted", None) => o.deleted = true,
            Tok::Short('o') | Tok::Long("others", None) => o.others = true,
            Tok::Long("exclude-standard", None) => o.exclude_standard = true,
            Tok::Short('z') => o.nul = true,
            Tok::Long("error-unmatch", None) => o.error_unmatch = true,
            Tok::Long("exclude-from", v) => {
                o.exclude_from
                    .push(a.long_value("exclude-from", v)?.to_string());
            }
            Tok::DashDash => {}
            Tok::Pos(p) => specs.push(p.to_string()),
            other => return Err(unsupported("ls-files", other)),
        }
    }
    let repo = Repo::discover(cx)?;
    repo.work_tree()?;
    let prefix = repo.prefix().unwrap_or_default();
    let pathspec = Pathspec::parse(&repo, &specs)?;
    let staged = index::load(&repo)?;
    let idx = index::with_intent(&repo, &staged)?;
    let mut lines: Vec<String> = Vec::new();
    let only_state = o.modified || o.deleted || o.others || o.unmerged;
    let listing_cached = o.cached || o.stage || !only_state;
    let conflicts = crate::unmerged::load(&repo)?;
    if o.unmerged {
        for (path, stages) in &conflicts {
            if !path.starts_with(&prefix) || !pathspec.matches(path) {
                continue;
            }
            for (stage, entry) in stages.entries() {
                lines.push(format!(
                    "{:06o} {} {}	{}",
                    entry.mode,
                    entry.oid,
                    stage,
                    name(&o, &path[prefix.len()..])
                ));
            }
        }
    }
    // The cached listing holds stage-0 entries and conflict stages together, sorted
    // by path and stage (a conflicted path lists once per surviving stage).
    let mut cached_lines: Vec<(String, u8, String)> = Vec::new();
    if listing_cached && !o.unmerged {
        for (path, stages) in &conflicts {
            if !path.starts_with(&prefix) || !pathspec.matches(path) {
                continue;
            }
            for (stage, entry) in stages.entries() {
                cached_lines.push((
                    path.clone(),
                    stage,
                    if o.stage {
                        format!(
                            "{:06o} {} {}	{}",
                            entry.mode,
                            entry.oid,
                            stage,
                            name(&o, &path[prefix.len()..])
                        )
                    } else {
                        name(&o, &path[prefix.len()..])
                    },
                ));
            }
        }
    }
    if listing_cached || o.modified || o.deleted {
        for (path, entry) in &idx {
            if !path.starts_with(&prefix) || !pathspec.matches(path) {
                continue;
            }
            let on_disk = workdir::read_entry(&repo, path)?;
            let gone = on_disk.is_none();
            let changed = on_disk.as_ref() != Some(entry);
            let shown = if o.stage {
                format!(
                    "{:06o} {} 0\t{}",
                    entry.mode,
                    entry.oid,
                    name(&o, &path[prefix.len()..])
                )
            } else {
                name(&o, &path[prefix.len()..])
            };
            // git checks each entry for deletion and then for modification; a deleted file is both.
            if listing_cached && !o.modified && !o.deleted {
                cached_lines.push((path.clone(), 0, shown.clone()));
            }
            if o.deleted && gone {
                lines.push(shown.clone());
            }
            if o.modified && changed {
                lines.push(shown);
            }
        }
    }
    cached_lines.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)));
    lines.extend(cached_lines.into_iter().map(|(_, _, line)| line));
    if o.others {
        if !o.exclude_from.is_empty() && !o.exclude_standard {
            return Err(Fail::refuse(
                "`ls-files --exclude-from` without `--exclude-standard` is not in the contract (TODO(git-stub-local))",
            ));
        }
        let mut ignore = Ignore::new(&repo);
        for file in &o.exclude_from {
            ignore = ignore.with_exclude_file(&repo.cwd.join(file))?;
        }
        let found = workdir::untracked(&repo, &idx, o.exclude_standard.then_some(&ignore), true)?;
        for path in found {
            if path.starts_with(&prefix) && pathspec.matches(path.trim_end_matches('/')) {
                lines.push(name(&o, &path[prefix.len()..]));
            }
        }
    }
    let end = if o.nul { '\0' } else { '\n' };
    for line in lines {
        cx.out(&format!("{line}{end}"));
    }
    if o.error_unmatch {
        let mut tracked: Vec<&str> = idx.keys().map(String::as_str).collect();
        tracked.extend(conflicts.keys().map(String::as_str));
        if let Some(raw) = pathspec.unmatched(&tracked).first() {
            return Err(Fail::Raw(
                1,
                format!(
                    "error: pathspec '{raw}' did not match any file(s) known to git\nDid you forget to 'git add'?\n"
                ),
            ));
        }
    }
    Ok(())
}

fn name(o: &Options, path: &str) -> String {
    if o.nul {
        path.to_string()
    } else {
        quote_path(path, false)
    }
}
