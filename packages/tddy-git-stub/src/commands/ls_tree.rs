//! `git ls-tree [-r] [-t] [-d] [-l] [-z] [--name-only] [--full-tree] <tree-ish> [<path>…]`

use crate::args::{unsupported, Args, Tok};
use crate::cx::Cx;
use crate::fail::{Fail, R};
use crate::oid::Oid;
use crate::quote::quote_path;
use crate::repo::Repo;
use crate::revparse::{peel, resolve};
use crate::tree::{read_tree, TreeEntry};

#[derive(Default)]
struct Options {
    recursive: bool,
    show_trees: bool,
    only_trees: bool,
    long: bool,
    nul: bool,
    name_only: bool,
}

pub fn run(cx: &Cx, args: &[String]) -> R<()> {
    let mut o = Options::default();
    let mut full_tree = false;
    let mut positional: Vec<&str> = Vec::new();
    let mut a = Args::new(args);
    while let Some(tok) = a.next() {
        match tok {
            Tok::Short('r') => o.recursive = true,
            Tok::Short('t') => o.show_trees = true,
            Tok::Short('d') => o.only_trees = true,
            Tok::Short('l') | Tok::Long("long", None) => o.long = true,
            Tok::Short('z') => o.nul = true,
            Tok::Long("name-only" | "name-status", None) => o.name_only = true,
            Tok::Long("full-tree", None) => full_tree = true,
            Tok::DashDash => {}
            Tok::Pos(p) => positional.push(p),
            other => return Err(unsupported("ls-tree", other)),
        }
    }
    let repo = Repo::discover(cx)?;
    let Some((spec, paths)) = positional.split_first() else {
        return Err(Fail::fatal("Not a valid object name"));
    };
    let oid = resolve(&repo, spec)?
        .ok_or_else(|| Fail::fatal(format!("Not a valid object name {spec}")))?;
    let mut root = peel(&repo, &oid, "tree")?.ok_or_else(|| Fail::fatal("not a tree object"))?;
    // From a subdirectory without --full-tree, git lists that directory's subtree with
    // paths relative to it: walk from the subtree the cwd names.
    if !full_tree {
        if let Some(prefix) = repo.prefix().filter(|p| !p.is_empty()) {
            for part in prefix.trim_end_matches('/').split('/') {
                let Some(entry) = read_tree(&repo.store, &root)?
                    .into_iter()
                    .find(|e| e.name == part && e.is_tree())
                else {
                    return Ok(());
                };
                root = entry.oid;
            }
        }
    }
    let mut lines = Vec::new();
    walk(&repo, &root, "", paths, &o, &mut lines)?;
    let end = if o.nul { '\0' } else { '\n' };
    for line in lines {
        cx.out(&format!("{line}{end}"));
    }
    Ok(())
}

/// How a path argument relates to an entry's full path.
enum Relation {
    /// The entry is, or is inside, the path.
    Selected,
    /// The entry is a directory above the path: look inside, show nothing.
    Ancestor,
    Unrelated,
}

fn relate(path: &str, specs: &[&str]) -> Relation {
    if specs.is_empty() {
        return Relation::Selected;
    }
    let mut relation = Relation::Unrelated;
    for spec in specs {
        let dir_spec = spec.ends_with('/');
        let spec = spec.trim_end_matches('/');
        let inside = path == spec && !dir_spec
            || path
                .strip_prefix(spec)
                .is_some_and(|rest| rest.starts_with('/'));
        if inside {
            return Relation::Selected;
        }
        if spec.starts_with(&format!("{path}/")) || (dir_spec && path == spec) {
            relation = Relation::Ancestor;
        }
    }
    relation
}

fn walk(
    repo: &Repo,
    tree: &Oid,
    base: &str,
    specs: &[&str],
    o: &Options,
    out: &mut Vec<String>,
) -> R<()> {
    for entry in read_tree(&repo.store, tree)? {
        let path = format!("{base}{}", entry.name);
        let relation = relate(&path, specs);
        let selected = matches!(relation, Relation::Selected);
        if matches!(relation, Relation::Unrelated) {
            continue;
        }
        let descend = entry.is_tree() && (o.recursive || !selected);
        if selected
            && (!descend || o.show_trees || o.only_trees)
            && (!o.only_trees || entry.is_tree())
        {
            out.push(line(repo, &entry, &path, o)?);
        }
        if descend {
            walk(repo, &entry.oid, &format!("{path}/"), specs, o, out)?;
        }
    }
    Ok(())
}

fn line(repo: &Repo, entry: &TreeEntry, path: &str, o: &Options) -> R<String> {
    let shown = if o.nul {
        path.to_string()
    } else {
        quote_path(path, false)
    };
    if o.name_only {
        return Ok(shown);
    }
    let size = if o.long {
        let size = match entry.type_name() {
            "blob" => repo.store.get(&entry.oid)?.body.len().to_string(),
            _ => "-".to_string(),
        };
        format!("{size:>7}\t")
    } else {
        String::new()
    };
    let sep = if o.long { " " } else { "\t" };
    Ok(format!(
        "{:06o} {} {}{sep}{size}{shown}",
        entry.mode,
        entry.type_name(),
        entry.oid
    ))
}
