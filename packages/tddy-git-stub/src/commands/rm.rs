//! `git rm [-f] [--cached] [-r] [-q] [--ignore-unmatch] [--] <pathspec>…`

use crate::args::{unsupported, Args, Tok};
use crate::cx::Cx;
use crate::fail::{Fail, R};
use crate::head;
use crate::index;
use crate::pathspec::Pathspec;
use crate::repo::Repo;
use crate::workdir;

pub fn run(cx: &Cx, args: &[String]) -> R<()> {
    let (mut force, mut cached, mut recursive, mut quiet, mut ignore_unmatch) =
        (false, false, false, false, false);
    let mut specs: Vec<String> = Vec::new();
    let mut a = Args::new(args);
    while let Some(tok) = a.next() {
        match tok {
            Tok::Short('f') | Tok::Long("force", None) => force = true,
            Tok::Long("cached", None) => cached = true,
            Tok::Short('r') => recursive = true,
            Tok::Short('q') | Tok::Long("quiet", None) => quiet = true,
            Tok::Long("ignore-unmatch", None) => ignore_unmatch = true,
            Tok::DashDash => {}
            Tok::Pos(p) => specs.push(p.to_string()),
            other => return Err(unsupported("rm", other)),
        }
    }
    let repo = Repo::discover(cx)?;
    repo.work_tree()?;
    if specs.is_empty() {
        return Err(Fail::Usage(
            "No pathspec was given. Which files should I remove?".into(),
        ));
    }
    let pathspec = Pathspec::parse(&repo, &specs)?;
    let mut idx = index::load(&repo)?;
    let tracked: Vec<&str> = idx.keys().map(String::as_str).collect();
    if !ignore_unmatch {
        if let Some(raw) = pathspec.unmatched(&tracked).first() {
            return Err(Fail::fatal(format!(
                "pathspec '{raw}' did not match any files"
            )));
        }
    }
    let targets: Vec<String> = idx
        .keys()
        .filter(|p| pathspec.matches(p))
        .cloned()
        .collect();
    if !recursive {
        refuse_directories(&repo, &specs, &targets)?;
    }
    if !force {
        check_safe(&repo, &idx, &targets, cached)?;
    }
    for path in &targets {
        idx.remove(path);
        if !cached {
            workdir::remove_path(&repo, path)?;
        }
        if !quiet {
            cx.out(&format!("rm '{path}'\n"));
        }
    }
    index::save(&repo, &idx)
}

/// A pathspec that selects files beneath it, rather than naming one, needs `-r`.
fn refuse_directories(repo: &Repo, specs: &[String], targets: &[String]) -> R<()> {
    for spec in specs {
        let rel = crate::paths::slash(
            crate::paths::normalize(&repo.cwd.join(spec))
                .strip_prefix(repo.work_tree()?)
                .unwrap_or(std::path::Path::new(spec)),
        );
        if !spec.contains(['*', '?', '['])
            && targets.iter().any(|t| t.starts_with(&format!("{rel}/")))
        {
            return Err(Fail::fatal(format!(
                "not removing '{spec}' recursively without -r"
            )));
        }
    }
    Ok(())
}

fn check_safe(repo: &Repo, idx: &crate::tree::Flat, targets: &[String], cached: bool) -> R<()> {
    let head = head::head_flat(repo)?;
    let (mut both, mut staged, mut local) = (Vec::new(), Vec::new(), Vec::new());
    for path in targets {
        let entry = idx.get(path);
        let on_disk = workdir::read_entry(repo, path)?;
        let modified = on_disk.is_some() && on_disk.as_ref() != entry;
        let is_staged = head.get(path) != entry;
        match (modified, is_staged) {
            (true, true) => both.push(path.clone()),
            (false, true) if !cached => staged.push(path.clone()),
            (true, false) if !cached => local.push(path.clone()),
            _ => {}
        }
    }
    let report = |paths: &[String], singular: &str, plural: &str, advice: &str| -> Option<String> {
        (!paths.is_empty()).then(|| {
            let (lead, text) = if paths.len() == 1 {
                ("file has", singular)
            } else {
                ("files have", plural)
            };
            let list: String = paths.iter().map(|p| format!("    {p}\n")).collect();
            format!("error: the following {lead} {text}:\n{list}{advice}\n")
        })
    };
    let mut text = String::new();
    text.extend(report(
        &both,
        "staged content different from both the\nfile and the HEAD",
        "staged content different from both the\nfile and the HEAD",
        "(use -f to force removal)",
    ));
    text.extend(report(
        &staged,
        "changes staged in the index",
        "changes staged in the index",
        "(use --cached to keep the file, or -f to force removal)",
    ));
    text.extend(report(
        &local,
        "local modifications",
        "local modifications",
        "(use --cached to keep the file, or -f to force removal)",
    ));
    if text.is_empty() {
        Ok(())
    } else {
        Err(Fail::Raw(1, text))
    }
}
