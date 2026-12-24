//! `git diff`: unified, stat, numstat, name-only and name-status over trees, the index
//! and the work tree. No rename detection, no textconv, no external diff.

use std::collections::{BTreeMap, BTreeSet};

use crate::args::{unsupported, Args, Tok};
use crate::cx::Cx;
use crate::diffs::xdiff::{self, Edit};
use crate::fail::{Fail, R};
use crate::index;
use crate::oid::Oid;
use crate::pathspec::Pathspec;
use crate::quote::quote_path;
use crate::repo::Repo;
use crate::revparse::{peel, resolve, resolve_commit};
use crate::store::Kind;
use crate::tree::{self, Entry, Flat, MODE_GITLINK, MODE_LINK};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Format {
    Unified,
    Stat,
    Numstat,
    NameOnly,
    NameStatus,
}

struct Options {
    format: Format,
    renames: bool,
    binary: bool,
    output: Option<String>,
    nul: bool,
    cached: bool,
    unmerged_only: bool,
    /// `--relative` (bare: the cwd) or `--relative=<path>`: show only the changes under
    /// that directory, with its prefix stripped. Resolved to a root-relative prefix in `run`.
    relative: Option<Option<String>>,
    prefix: String,
    revs: Vec<String>,
    paths: Vec<String>,
    /// Whether `--` separated revisions from paths.
    dashdash: bool,
}

fn parse(args: &[String]) -> R<Options> {
    let mut o = Options {
        format: Format::Unified,
        renames: true,
        binary: false,
        output: None,
        nul: false,
        cached: false,
        unmerged_only: false,
        relative: None,
        prefix: String::new(),
        revs: Vec::new(),
        paths: Vec::new(),
        dashdash: false,
    };
    let mut explicit_format = false;
    let mut format = |o: &mut Options, f: Format| {
        if explicit_format && o.format != f {
            return Err(Fail::refuse(
                "combining diff formats is not in the contract",
            ));
        }
        explicit_format = true;
        o.format = f;
        Ok(())
    };
    let mut a = Args::new(args);
    while let Some(tok) = a.next() {
        match tok {
            Tok::Long("stat", None) => format(&mut o, Format::Stat)?,
            Tok::Long("numstat", None) => format(&mut o, Format::Numstat)?,
            Tok::Long("name-only", None) => format(&mut o, Format::NameOnly)?,
            Tok::Long("name-status", None) => format(&mut o, Format::NameStatus)?,
            Tok::Short('p') | Tok::Short('u') | Tok::Long("patch", None) => {
                format(&mut o, Format::Unified)?
            }
            Tok::Long("binary", None) => o.binary = true,
            Tok::Long("relative", value) => o.relative = Some(value.map(|v| v.to_string())),
            Tok::Long("output", value) => {
                o.output = Some(a.long_value("output", value)?.to_string())
            }
            Tok::Short('z') => o.nul = true,
            Tok::Long("cached", None) | Tok::Long("staged", None) => o.cached = true,
            Tok::Long("diff-filter", value) => {
                if a.long_value("diff-filter", value)? != "U" {
                    return Err(Fail::refuse("only `--diff-filter=U` is in the contract"));
                }
                o.unmerged_only = true;
            }
            Tok::Long("no-renames", None) => o.renames = false,
            Tok::Long("find-renames", None) => o.renames = true,
            Tok::Long("no-color", None)
            | Tok::Long("no-ext-diff", None)
            | Tok::Long("no-textconv", None) => {}
            Tok::Pos(rev) => o.revs.push(rev.to_string()),
            Tok::DashDash => {
                o.dashdash = true;
                o.paths.extend(a.rest().iter().map(|s| s.to_string()));
            }
            other => return Err(unsupported("diff", other)),
        }
    }
    Ok(o)
}

/// One side of the comparison and how to read its blobs.
enum Side {
    Tree(Flat),
    Index(Flat),
    Worktree,
}

impl Side {
    fn get(&self, repo: &Repo, path: &str) -> R<Option<Entry>> {
        match self {
            Side::Tree(flat) | Side::Index(flat) => Ok(flat.get(path).copied()),
            Side::Worktree => workdir_entry(repo, path),
        }
    }

    fn bytes(&self, repo: &Repo, path: &str, entry: &Entry) -> R<Vec<u8>> {
        match self {
            Side::Tree(_) | Side::Index(_) => {
                let object = repo.store.get(&entry.oid)?;
                if object.kind != Kind::Blob {
                    return Err(Fail::fatal(format!("object {} is not a blob", entry.oid)));
                }
                Ok(object.body)
            }
            Side::Worktree => workdir_bytes(repo, path),
        }
    }
}

fn workdir_entry(repo: &Repo, path: &str) -> R<Option<Entry>> {
    crate::workdir::read_entry(repo, path)
}

fn workdir_bytes(repo: &Repo, path: &str) -> R<Vec<u8>> {
    let full = repo.work_tree()?.join(path);
    let meta = std::fs::symlink_metadata(&full).map_err(Fail::from)?;
    if meta.file_type().is_symlink() {
        return Ok(std::fs::read_link(&full)
            .map_err(Fail::from)?
            .as_os_str()
            .as_encoded_bytes()
            .to_vec());
    }
    std::fs::read(&full).map_err(Fail::from)
}

/// A path's old and new entries with their contents.
struct Pair {
    path: String,
    /// The path this one was renamed from, with the similarity percentage.
    from: Option<(String, u64)>,
    old: Option<(Entry, Vec<u8>)>,
    new: Option<(Entry, Vec<u8>)>,
}

pub fn run(cx: &Cx, args: &[String]) -> R<()> {
    let mut opts = parse(args)?;
    let repo = Repo::discover(cx)?;
    if let Some(relative) = &opts.relative {
        let root = repo.work_tree()?;
        let base = match relative {
            Some(path) => crate::paths::normalize(&cx.cwd.join(path)),
            None => crate::paths::normalize(&cx.cwd),
        };
        opts.prefix = base
            .strip_prefix(root)
            .map(crate::paths::slash)
            .map_err(|_| {
                Fail::fatal(format!(
                    "--relative: {} is not under the working tree {}",
                    base.display(),
                    root.display()
                ))
            })?;
    }
    split_positionals(&repo, &mut opts)?;
    if opts.revs.len() >= 3 {
        return Err(Fail::refuse(
            "a diff of 3 or more revisions is not in the contract",
        ));
    }
    if opts.cached && opts.revs.len() == 2 {
        return Err(Fail::Usage(
            "usage: git diff [<options>] --cached [<commit>] [--] [<path>...]".into(),
        ));
    }
    let (old_side, new_side) = sides(&repo, &opts)?;
    let olds = load_side(&old_side);
    let news = load_side(&new_side);
    let mut paths: BTreeSet<&str> = BTreeSet::new();
    paths.extend(olds.keys().map(String::as_str));
    paths.extend(news.keys().map(String::as_str));
    // A conflicted path sits in neither the index nor (as a stage) any tree, but a
    // work-tree or index comparison still reports it.
    let conflicts = crate::unmerged::load(&repo)?;
    if matches!(new_side, Side::Worktree)
        || matches!(old_side, Side::Index(_))
        || matches!(new_side, Side::Index(_))
    {
        paths.extend(conflicts.keys().map(String::as_str));
    }
    let pathspec = match repo.is_bare() {
        // `Pathspec::parse` needs a work tree; bare diffs take no paths.
        true if opts.paths.is_empty() => Pathspec::match_all(),
        true => {
            return Err(Fail::refuse(
                "pathspecs in a bare repository are not in the contract",
            ));
        }
        false => Pathspec::parse(&repo, &opts.paths)?,
    };
    let mut pairs: Vec<Pair> = Vec::new();
    for path in paths {
        if !pathspec.matches(path) {
            continue;
        }
        let old = old_side.get(&repo, path)?;
        let new = new_side.get(&repo, path)?;
        if old == new {
            continue;
        }
        if let Some(entry) = old
            .as_ref()
            .or(new.as_ref())
            .filter(|e| e.mode == MODE_GITLINK)
        {
            let _ = entry;
            return Err(Fail::refuse("submodules are not in the contract"));
        }
        let old_item = match old {
            Some(entry) => Some((entry, old_side.bytes(&repo, path, &entry)?)),
            None => None,
        };
        let new_item = match new {
            Some(entry) => Some((entry, new_side.bytes(&repo, path, &entry)?)),
            None => None,
        };
        pairs.push(Pair {
            path: path.to_string(),
            from: None,
            old: old_item,
            new: new_item,
        });
    }
    if opts.renames {
        pair_renames(&repo, &mut pairs)?;
    }
    if !opts.dashdash && opts.revs.is_empty() && !opts.paths.is_empty() && pairs.is_empty() {
        // Greedy fallback: the paths must name something tracked, or the first names nothing.
        let tracked: Vec<&str> = olds.keys().chain(news.keys()).map(String::as_str).collect();
        if pathspec.unmatched(&tracked).len() == opts.paths.len() {
            return Err(unknown(&opts.paths[0]));
        }
    }
    if !opts.prefix.is_empty() {
        let prefix = opts.prefix.clone();
        pairs.retain(|p| p.path == prefix || p.path.starts_with(&format!("{prefix}/")));
        for pair in &mut pairs {
            if let Some(stripped) = pair.path.strip_prefix(&format!("{prefix}/")) {
                pair.path = stripped.to_string();
            }
        }
    }
    if opts.unmerged_only {
        let wanted: Vec<String> = conflicts
            .keys()
            .filter(|path| pathspec.matches(path))
            .cloned()
            .collect();
        pairs.retain(|pair| wanted.contains(&pair.path));
        for path in &wanted {
            if !pairs.iter().any(|pair| &pair.path == path) {
                pairs.push(Pair {
                    path: path.clone(),
                    from: None,
                    old: None,
                    new: None,
                });
            }
        }
        pairs.sort_by(|a, b| a.path.cmp(&b.path));
    }
    let mut out: Vec<u8> = Vec::new();
    let plain = opts.revs.is_empty() && !opts.cached;
    match opts.format {
        Format::Unified => {
            for pair in &pairs {
                match conflicts.get(&pair.path) {
                    Some(stages) if plain || opts.unmerged_only => {
                        render_combined(&repo, pair, stages, &opts, &mut out)?
                    }
                    Some(_) if opts.cached => {
                        push(&mut out, format!("* Unmerged path {}\n", pair.path))
                    }
                    _ => render_unified(&repo, std::slice::from_ref(pair), &opts, &mut out)?,
                }
            }
        }
        Format::Stat => render_stat(&pairs, &opts, &mut out),
        Format::Numstat => {
            for pair in &pairs {
                if conflicts.contains_key(&pair.path) {
                    push(&mut out, format!("-\t-\t{}\n", show(&pair.path, opts.nul)));
                } else {
                    render_numstat(std::slice::from_ref(pair), &opts, &mut out);
                }
            }
        }
        Format::NameOnly => render_name_only(&pairs, &opts, &mut out),
        Format::NameStatus => {
            for pair in &pairs {
                if conflicts.contains_key(&pair.path) {
                    if opts.nul {
                        out.extend_from_slice(b"U\0");
                        out.extend_from_slice(pair.path.as_bytes());
                        out.push(0);
                    } else {
                        push(&mut out, format!("U\t{}\n", show(&pair.path, opts.nul)));
                    }
                } else {
                    render_name_status(std::slice::from_ref(pair), &opts, &mut out);
                }
            }
        }
    }
    match opts.output {
        Some(file) => {
            let absolute = cx.absolute(&file);
            std::fs::write(&absolute, &out).map_err(Fail::from)?;
            Ok(())
        }
        None => {
            cx.out_bytes(&out);
            Ok(())
        }
    }
}

/// Fold a deletion and an addition the rename detector pairs into one rename pair.
fn pair_renames(repo: &Repo, pairs: &mut Vec<Pair>) -> R<()> {
    let removed: Vec<(String, Entry)> = pairs
        .iter()
        .filter(|p| p.new.is_none())
        .map(|p| (p.path.clone(), p.old.as_ref().unwrap().0))
        .collect();
    let added: Vec<(String, Entry)> = pairs
        .iter()
        .filter(|p| p.old.is_none())
        .map(|p| (p.path.clone(), p.new.as_ref().unwrap().0))
        .collect();
    if removed.is_empty() || added.is_empty() {
        return Ok(());
    }
    let detected = crate::rename::detect(repo, &removed, &added)?;
    for pair in detected {
        let Some(deleted_at) = pairs
            .iter()
            .position(|p| p.new.is_none() && p.path == pair.from)
        else {
            continue;
        };
        let deleted = pairs.remove(deleted_at);
        let Some(added_at) = pairs
            .iter()
            .position(|p| p.old.is_none() && p.path == pair.to)
        else {
            pairs.push(deleted);
            continue;
        };
        let added = pairs.remove(added_at);
        pairs.push(Pair {
            path: added.path,
            from: Some((pair.from.clone(), pair.percent())),
            old: deleted.old,
            new: added.new,
        });
    }
    pairs.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(())
}

/// Sort positionals into revisions and paths. With `--`, everything before it is a
/// revision; without, leading arguments that resolve as revisions are revisions and the first
/// that does not starts the paths.
fn split_positionals(repo: &Repo, opts: &mut Options) -> R<()> {
    let mut revs: Vec<String> = Vec::new();
    for rev in std::mem::take(&mut opts.revs) {
        if rev.contains("...") {
            return Err(Fail::refuse(
                "a symmetric diff (`A...B`) is not in the contract",
            ));
        }
        if let Some((from, to)) = rev.split_once("..") {
            if resolve(repo, &rev)?.is_some() {
                revs.push(rev);
            } else {
                revs.push(if from.is_empty() {
                    "HEAD".into()
                } else {
                    from.into()
                });
                revs.push(if to.is_empty() {
                    "HEAD".into()
                } else {
                    to.into()
                });
            }
        } else {
            revs.push(rev);
        }
    }
    opts.revs = revs;
    if opts.dashdash {
        return Ok(());
    }
    // No `--`: move trailing non-revisions to the paths.
    let mut split = opts.revs.len();
    for (i, rev) in opts.revs.iter().enumerate() {
        if resolve(repo, rev)?.is_none() {
            split = i;
            break;
        }
    }
    let mut paths: Vec<String> = opts.revs.split_off(split);
    paths.extend(std::mem::take(&mut opts.paths));
    opts.paths = paths;
    Ok(())
}

/// The two sides for the parsed form.
fn sides(repo: &Repo, opts: &Options) -> R<(Side, Side)> {
    let tree_of = |rev: &str| -> R<Flat> {
        let oid = resolve(repo, rev)?.ok_or_else(|| unknown(rev))?;
        let tree = peel(repo, &oid, "tree")?.ok_or_else(|| {
            Fail::refuse(format!("a diff of non-tree `{rev}` is not in the contract"))
        })?;
        tree::flatten(&repo.store, &tree)
    };
    match (opts.cached, opts.revs.as_slice()) {
        (false, []) => {
            let index = index::load(repo)?;
            index::with_intent(repo, &index)?;
            Ok((Side::Index(index), Side::Worktree))
        }
        (true, []) => Ok((
            Side::Tree(head_tree(repo)?),
            Side::Index(index::load(repo)?),
        )),
        (false, [rev]) => Ok((Side::Tree(tree_of(rev)?), Side::Worktree)),
        (true, [rev]) => Ok((Side::Tree(tree_of(rev)?), Side::Index(index::load(repo)?))),
        (false, [a, b]) => Ok((Side::Tree(tree_of(a)?), Side::Tree(tree_of(b)?))),
        _ => unreachable!("revs validated above"),
    }
}

fn unknown(rev: &str) -> Fail {
    crate::commands::unknown_revision(rev)
}

/// HEAD's tree, or the empty tree when no commit exists yet.
fn head_tree(repo: &Repo) -> R<Flat> {
    match resolve_commit(repo, "HEAD")? {
        Some(oid) => {
            let commit = crate::commit::read_commit(&repo.store, &oid)?;
            tree::flatten(&repo.store, &commit.tree)
        }
        None => Ok(BTreeMap::new()),
    }
}

/// The flat entries of a side (`Worktree` contributes nothing; its paths come from the other).
fn load_side(side: &Side) -> Flat {
    match side {
        Side::Tree(flat) | Side::Index(flat) => flat.clone(),
        Side::Worktree => BTreeMap::new(),
    }
}

/// Display path: raw with `-z`, C-quoted otherwise.
fn show(path: &str, nul: bool) -> String {
    match nul {
        true => path.to_string(),
        false => quote_path(path, false),
    }
}

/// Line counts and hunks for a text pair.
struct TextDiff<'a> {
    hunks: Vec<xdiff::Hunk>,
    added: usize,
    removed: usize,
    old_lines: Vec<xdiff::Line<'a>>,
    new_lines: Vec<xdiff::Line<'a>>,
}

fn text_diff<'a>(old: &'a [u8], new: &'a [u8]) -> TextDiff<'a> {
    let old_lines = xdiff::split_lines(old);
    let new_lines = xdiff::split_lines(new);
    let hunks = xdiff::diff_lines(&old_lines, &new_lines);
    let (mut added, mut removed) = (0, 0);
    for hunk in &hunks {
        for (edit, _, _) in &hunk.ops {
            match edit {
                Edit::Ins => added += 1,
                Edit::Del => removed += 1,
                Edit::Eq => {}
            }
        }
    }
    TextDiff {
        hunks,
        added,
        removed,
        old_lines,
        new_lines,
    }
}

/// One rename: its header, mode lines, similarity and `rename from/to`, then the
/// content change (binary note, or index plus hunks) when the content moved too.
fn render_rename(
    repo: &Repo,
    out: &mut Vec<u8>,
    pair: &Pair,
    from: &str,
    percent: u64,
    opts: &Options,
) -> R<()> {
    let (old_entry, old_bytes) = pair.old.as_ref().unwrap();
    let (new_entry, new_bytes) = pair.new.as_ref().unwrap();
    push(
        out,
        format!(
            "diff --git a/{} b/{}\n",
            show(from, opts.nul),
            show(&pair.path, opts.nul)
        ),
    );
    let mode_change = old_entry.mode != new_entry.mode;
    if mode_change {
        push(
            out,
            format!(
                "old mode {:o}\nnew mode {:o}\n",
                old_entry.mode, new_entry.mode
            ),
        );
    }
    push(out, format!("similarity index {percent}%\n"));
    push(out, format!("rename from {}\n", show(from, opts.nul)));
    push(out, format!("rename to {}\n", show(&pair.path, opts.nul)));
    if old_entry.oid == new_entry.oid {
        return Ok(());
    }
    if xdiff::is_binary(old_bytes, new_bytes) {
        if opts.binary {
            index_line_full(
                out,
                Some(&old_entry.oid),
                Some(&new_entry.oid),
                mode_suffix(mode_change, old_entry.mode),
            );
            binary_patch(out, old_bytes, new_bytes);
        } else {
            push(
                out,
                format!(
                    "Binary files a/{} and b/{} differ\n",
                    show(from, opts.nul),
                    show(&pair.path, opts.nul)
                ),
            );
        }
        return Ok(());
    }
    index_line(
        repo,
        out,
        Some(&old_entry.oid),
        Some(&new_entry.oid),
        mode_suffix(mode_change, old_entry.mode),
    )?;
    minus_plus(out, Some(from), Some(&pair.path), opts);
    render_hunks(out, &text_diff(old_bytes, new_bytes));
    Ok(())
}

/// The `--stat` block between two trees, as a clean merge or fast-forward prints it.
pub(crate) fn stat_between(repo: &Repo, old: &Flat, new: &Flat) -> R<String> {
    let mut pairs: Vec<Pair> = Vec::new();
    let paths: std::collections::BTreeSet<&String> = old.keys().chain(new.keys()).collect();
    for path in paths {
        let (before, after) = (old.get(path), new.get(path));
        if before == after {
            continue;
        }
        let item = |side: &Flat| -> R<Option<(Entry, Vec<u8>)>> {
            match side.get(path) {
                None => Ok(None),
                Some(entry) => Ok(Some((*entry, repo.store.get(&entry.oid)?.body))),
            }
        };
        pairs.push(Pair {
            path: path.clone(),
            from: None,
            old: item(old)?,
            new: item(new)?,
        });
    }
    pair_renames(repo, &mut pairs)?;
    let opts = Options {
        format: Format::Stat,
        renames: true,
        binary: false,
        output: None,
        nul: false,
        cached: false,
        unmerged_only: false,
        relative: None,
        prefix: String::new(),
        revs: Vec::new(),
        paths: Vec::new(),
        dashdash: false,
    };
    let mut out = Vec::new();
    render_stat(&pairs, &opts, &mut out);
    Ok(String::from_utf8_lossy(&out).into_owned())
}

/// One line of a combined diff: how it stands against ours, against theirs, its bytes.
struct CRow {
    marks: (char, char),
    bytes: Vec<u8>,
    terminated: bool,
    /// Lines of each side consumed before this row.
    starts: (usize, usize, usize),
    work: bool,
}

/// The combined (`diff --cc`) rendering of one unmerged path: the work-tree bytes
/// against both stage parents, two mark columns, three lines of context.
fn render_combined(
    repo: &Repo,
    pair: &Pair,
    stages: &crate::unmerged::Stages,
    opts: &Options,
    out: &mut Vec<u8>,
) -> R<()> {
    let blob = |entry: Option<crate::tree::Entry>| -> R<Vec<u8>> {
        match entry {
            None => Ok(Vec::new()),
            Some(entry) => Ok(repo.store.get(&entry.oid)?.body),
        }
    };
    let our_bytes = blob(stages.ours)?;
    let their_bytes = blob(stages.theirs)?;
    let work_bytes = match &pair.new {
        Some((_, bytes)) => bytes.clone(),
        None => workdir_bytes(repo, &pair.path).unwrap_or_default(),
    };
    if xdiff::is_binary(&our_bytes, &work_bytes) || xdiff::is_binary(&their_bytes, &work_bytes) {
        // A binary conflict has no combined hunks; git still heads it.
        push(out, format!("diff --cc {}\n", show(&pair.path, opts.nul)));
        return Ok(());
    }
    let ours = xdiff::split_lines(&our_bytes);
    let theirs = xdiff::split_lines(&their_bytes);
    let work = xdiff::split_lines(&work_bytes);
    let rows = combined_rows(&ours, &theirs, &work);
    // Group changed rows with three lines of context.
    let changed: Vec<usize> = rows
        .iter()
        .enumerate()
        .filter(|(_, row)| row.marks != (' ', ' '))
        .map(|(at, _)| at)
        .collect();
    if changed.is_empty() {
        return Ok(());
    }
    let mut hunks: Vec<(usize, usize)> = Vec::new();
    for at in changed {
        let (start, end) = (at.saturating_sub(3), (at + 4).min(rows.len()));
        match hunks.last_mut() {
            Some(last) if start <= last.1 => last.1 = last.1.max(end),
            _ => hunks.push((start, end)),
        }
    }
    let abbrev = |entry: Option<crate::tree::Entry>| -> R<String> {
        match entry {
            None => Ok("0000000".to_string()),
            Some(entry) => repo.store.abbreviate(&entry.oid, 7),
        }
    };
    push(out, format!("diff --cc {}\n", show(&pair.path, opts.nul)));
    push(
        out,
        format!(
            "index {},{}..0000000\n",
            abbrev(stages.ours)?,
            abbrev(stages.theirs)?
        ),
    );
    push(out, format!("--- a/{}\n", show(&pair.path, opts.nul)));
    push(out, format!("+++ b/{}\n", show(&pair.path, opts.nul)));
    for (start, end) in hunks {
        let slice = &rows[start..end];
        let lens = (
            slice.iter().filter(|r| r.marks.0 != '+').count(),
            slice.iter().filter(|r| r.marks.1 != '+').count(),
            slice.iter().filter(|r| r.work).count(),
        );
        let starts = slice[0].starts;
        push(
            out,
            format!(
                "@@@ -{} -{} +{} @@@\n",
                crange(starts.0, lens.0),
                crange(starts.1, lens.1),
                crange(starts.2, lens.2)
            ),
        );
        for row in slice {
            out.push(row.marks.0 as u8);
            out.push(row.marks.1 as u8);
            out.extend_from_slice(&row.bytes);
            out.push(b'\n');
            if !row.terminated {
                push(out, "\\ No newline at end of file\n".to_string());
            }
        }
    }
    Ok(())
}

fn crange(start: usize, len: usize) -> String {
    // Combined ranges always carry their count, where a unified range drops `,1`.
    match len {
        0 => format!("{start},0"),
        _ => format!("{},{len}", start + 1),
    }
}

fn combined_rows(ours: &[xdiff::Line], theirs: &[xdiff::Line], work: &[xdiff::Line]) -> Vec<CRow> {
    let analyse = |parent: &[xdiff::Line]| -> (Vec<Option<usize>>, Vec<Vec<usize>>) {
        let mut matched: Vec<Option<usize>> = vec![None; work.len()];
        let mut deleted: Vec<Vec<usize>> = vec![Vec::new(); work.len() + 1];
        for (edit, parent_at, work_at) in xdiff::diff_script(parent, work) {
            match edit {
                Edit::Eq => matched[work_at] = Some(parent_at),
                Edit::Del => deleted[work_at].push(parent_at),
                Edit::Ins => {}
            }
        }
        (matched, deleted)
    };
    let (matched_o, deleted_o) = analyse(ours);
    let (matched_t, deleted_t) = analyse(theirs);
    let mut rows: Vec<CRow> = Vec::new();
    let (mut o_at, mut t_at, mut w_at) = (0usize, 0usize, 0usize);
    let emit = |rows: &mut Vec<CRow>,
                marks: (char, char),
                line: &xdiff::Line,
                work: bool,
                o: &mut usize,
                t: &mut usize,
                w: &mut usize| {
        rows.push(CRow {
            marks,
            bytes: line.bytes.to_vec(),
            terminated: line.terminated,
            starts: (*o, *t, *w),
            work,
        });
        if marks.0 != '+' {
            *o += 1;
        }
        if marks.1 != '+' {
            *t += 1;
        }
        if work {
            *w += 1;
        }
    };
    for gap in 0..=work.len() {
        // Lines one or both parents lost at this point of the work file.
        let (d_o, d_t) = (&deleted_o[gap], &deleted_t[gap]);
        let mut used_t = vec![false; d_t.len()];
        for parent_at in d_o {
            let line = ours[*parent_at];
            let paired = d_t
                .iter()
                .enumerate()
                .find(|(at, other)| !used_t[*at] && theirs[**other] == line)
                .map(|(at, _)| at);
            match paired {
                Some(at) => {
                    used_t[at] = true;
                    emit(
                        &mut rows,
                        ('-', '-'),
                        &line,
                        false,
                        &mut o_at,
                        &mut t_at,
                        &mut w_at,
                    );
                }
                None => emit(
                    &mut rows,
                    ('-', ' '),
                    &line,
                    false,
                    &mut o_at,
                    &mut t_at,
                    &mut w_at,
                ),
            }
        }
        for (at, parent_at) in d_t.iter().enumerate() {
            if !used_t[at] {
                emit(
                    &mut rows,
                    (' ', '-'),
                    &theirs[*parent_at],
                    false,
                    &mut o_at,
                    &mut t_at,
                    &mut w_at,
                );
            }
        }
        if gap == work.len() {
            break;
        }
        let line = work[gap];
        let marks = (
            if matched_o[gap].is_some() { ' ' } else { '+' },
            if matched_t[gap].is_some() { ' ' } else { '+' },
        );
        emit(
            &mut rows, marks, &line, true, &mut o_at, &mut t_at, &mut w_at,
        );
    }
    rows
}

fn render_unified(repo: &Repo, pairs: &[Pair], opts: &Options, out: &mut Vec<u8>) -> R<()> {
    for pair in pairs {
        if let Some((from, percent)) = &pair.from {
            render_rename(repo, out, pair, from, *percent, opts)?;
            continue;
        }
        match (&pair.old, &pair.new) {
            (None, Some((entry, bytes))) => {
                added_block(repo, out, &pair.path, entry, bytes, opts)?;
            }
            (Some((entry, bytes)), None) => {
                deleted_block(repo, out, &pair.path, entry, bytes, opts)?;
            }
            (Some((old_entry, old_bytes)), Some((new_entry, new_bytes))) => {
                let mode_change = old_entry.mode != new_entry.mode;
                if mode_change && old_entry.oid == new_entry.oid {
                    push(
                        out,
                        format!("diff --git a/{p} b/{p}\n", p = show(&pair.path, opts.nul)),
                    );
                    push(
                        out,
                        format!(
                            "old mode {:o}\nnew mode {:o}\n",
                            old_entry.mode, new_entry.mode
                        ),
                    );
                } else if is_link(old_entry.mode) != is_link(new_entry.mode) {
                    // A type change renders as a deletion followed by an addition.
                    deleted_block(repo, out, &pair.path, old_entry, old_bytes, opts)?;
                    added_block(repo, out, &pair.path, new_entry, new_bytes, opts)?;
                } else if xdiff::is_binary(old_bytes, new_bytes) {
                    push(
                        out,
                        format!("diff --git a/{p} b/{p}\n", p = show(&pair.path, opts.nul)),
                    );
                    if mode_change {
                        push(
                            out,
                            format!(
                                "old mode {:o}\nnew mode {:o}\n",
                                old_entry.mode, new_entry.mode
                            ),
                        );
                    }
                    if opts.binary {
                        index_line_full(
                            out,
                            Some(&old_entry.oid),
                            Some(&new_entry.oid),
                            mode_suffix(mode_change, old_entry.mode),
                        );
                        binary_patch(out, old_bytes, new_bytes);
                    } else {
                        index_line(
                            repo,
                            out,
                            Some(&old_entry.oid),
                            Some(&new_entry.oid),
                            mode_suffix(mode_change, old_entry.mode),
                        )?;
                        push(
                            out,
                            format!(
                                "Binary files a/{p} and b/{p} differ\n",
                                p = show(&pair.path, opts.nul)
                            ),
                        );
                    }
                } else {
                    push(
                        out,
                        format!("diff --git a/{p} b/{p}\n", p = show(&pair.path, opts.nul)),
                    );
                    if mode_change {
                        push(
                            out,
                            format!(
                                "old mode {:o}\nnew mode {:o}\n",
                                old_entry.mode, new_entry.mode
                            ),
                        );
                    }
                    index_line(
                        repo,
                        out,
                        Some(&old_entry.oid),
                        Some(&new_entry.oid),
                        mode_suffix(mode_change, old_entry.mode),
                    )?;
                    minus_plus(out, Some(&pair.path), Some(&pair.path), opts);
                    render_hunks(out, &text_diff(old_bytes, new_bytes));
                }
            }
            (None, None) => unreachable!("pairs always have a side"),
        }
    }
    Ok(())
}

/// The `index <a>..<b>[ <mode>]` line; `mode` is `None` when the sides differ or a side is missing.
fn index_line(
    repo: &Repo,
    out: &mut Vec<u8>,
    old: Option<&Oid>,
    new: Option<&Oid>,
    mode: Option<u32>,
) -> R<()> {
    let short = |oid: Option<&Oid>| -> R<String> {
        match oid {
            Some(oid) => repo.store.abbreviate(oid, 7),
            None => Ok("0000000".to_string()),
        }
    };
    let mut line = format!("index {}..{}", short(old)?, short(new)?);
    if let Some(mode) = mode {
        line.push_str(&format!(" {mode:o}"));
    }
    line.push('\n');
    push(out, line);
    Ok(())
}

/// The `index` line with full hashes, which is the form a binary patch carries.
fn index_line_full(out: &mut Vec<u8>, old: Option<&Oid>, new: Option<&Oid>, mode: Option<u32>) {
    let full = |oid: Option<&Oid>| match oid {
        Some(oid) => oid.to_string(),
        None => "0".repeat(40),
    };
    let mut line = format!("index {}..{}", full(old), full(new));
    if let Some(mode) = mode {
        line.push_str(&format!(" {mode:o}"));
    }
    line.push('\n');
    push(out, line);
}

/// The mode suffix of an `index` line: the shared mode, or nothing when the modes differ.
fn mode_suffix(mode_change: bool, mode: u32) -> Option<u32> {
    (!mode_change).then_some(mode)
}

fn added_block(
    repo: &Repo,
    out: &mut Vec<u8>,
    path: &str,
    entry: &Entry,
    bytes: &[u8],
    opts: &Options,
) -> R<()> {
    push(
        out,
        format!("diff --git a/{p} b/{p}\n", p = show(path, opts.nul)),
    );
    push(out, format!("new file mode {:o}\n", entry.mode));
    if xdiff::is_binary(b"", bytes) && opts.binary {
        index_line_full(out, None, Some(&entry.oid), None);
        binary_patch(out, b"", bytes);
        return Ok(());
    }
    index_line(repo, out, None, Some(&entry.oid), None)?;
    if xdiff::is_binary(b"", bytes) {
        push(
            out,
            format!(
                "Binary files /dev/null and b/{p} differ\n",
                p = show(path, opts.nul)
            ),
        );
    } else {
        let diff = text_diff(b"", bytes);
        if !diff.hunks.is_empty() {
            minus_plus(out, None, Some(path), opts);
            render_hunks(out, &diff);
        }
    }
    Ok(())
}

fn deleted_block(
    repo: &Repo,
    out: &mut Vec<u8>,
    path: &str,
    entry: &Entry,
    bytes: &[u8],
    opts: &Options,
) -> R<()> {
    push(
        out,
        format!("diff --git a/{p} b/{p}\n", p = show(path, opts.nul)),
    );
    push(out, format!("deleted file mode {:o}\n", entry.mode));
    if xdiff::is_binary(bytes, b"") && opts.binary {
        index_line_full(out, Some(&entry.oid), None, None);
        binary_patch(out, bytes, b"");
        return Ok(());
    }
    index_line(repo, out, Some(&entry.oid), None, None)?;
    if xdiff::is_binary(bytes, b"") {
        push(
            out,
            format!(
                "Binary files a/{p} and /dev/null differ\n",
                p = show(path, opts.nul)
            ),
        );
    } else {
        let diff = text_diff(bytes, b"");
        if !diff.hunks.is_empty() {
            minus_plus(out, Some(path), None, opts);
            render_hunks(out, &diff);
        }
    }
    Ok(())
}

/// A `GIT binary patch` body: a literal for the postimage, a literal for the
/// preimage, each followed by a blank line (git's own layout).
fn binary_patch(out: &mut Vec<u8>, old: &[u8], new: &[u8]) {
    push(out, "GIT binary patch\n".to_string());
    push(out, format!("literal {}\n", new.len()));
    out.extend_from_slice(crate::diffs::binpatch::encode_literal(new).as_bytes());
    push(out, "\n".to_string());
    push(out, format!("literal {}\n", old.len()));
    out.extend_from_slice(crate::diffs::binpatch::encode_literal(old).as_bytes());
    push(out, "\n".to_string());
}

/// The `---`/`+++` lines; a missing side is `/dev/null`.
fn minus_plus(out: &mut Vec<u8>, old: Option<&str>, new: Option<&str>, opts: &Options) {
    let side = |path: Option<&str>, prefix: &str| match path {
        Some(p) => format!("{prefix}/{p}", p = show(p, opts.nul)),
        None => "/dev/null".to_string(),
    };
    push(
        out,
        format!("--- {}\n+++ {}\n", side(old, "a"), side(new, "b")),
    );
}

fn render_hunks(out: &mut Vec<u8>, diff: &TextDiff) {
    for hunk in &diff.hunks {
        push(out, xdiff::hunk_header(hunk));
        if let Some(name) = xdiff::funcname(&diff.old_lines, hunk.old_start) {
            out.push(b' ');
            out.extend_from_slice(name);
        }
        out.push(b'\n');
        for (edit, old_at, new_at) in &hunk.ops {
            let (prefix, line) = match edit {
                Edit::Eq => (b' ', &diff.old_lines[*old_at]),
                Edit::Del => (b'-', &diff.old_lines[*old_at]),
                Edit::Ins => (b'+', &diff.new_lines[*new_at]),
            };
            out.push(prefix);
            out.extend_from_slice(line.bytes);
            match line.terminated {
                true => out.push(b'\n'),
                false => out.extend_from_slice(b"\n\\ No newline at end of file\n"),
            }
        }
    }
}

fn is_link(mode: u32) -> bool {
    mode == MODE_LINK
}

fn push(out: &mut Vec<u8>, text: String) {
    out.extend_from_slice(text.as_bytes());
}

/// One `--stat` row: line counts, or byte sizes for a binary pair.
struct StatRow {
    path: String,
    added: usize,
    removed: usize,
    binary: Option<(usize, usize)>,
}

fn stat_rows(pairs: &[Pair]) -> Vec<StatRow> {
    let mut rows = Vec::new();
    for pair in pairs {
        let row = match (&pair.old, &pair.new) {
            (None, Some((_, bytes))) => match xdiff::is_binary(b"", bytes) {
                true => StatRow {
                    path: pair.path.clone(),
                    added: 0,
                    removed: 0,
                    binary: Some((0, bytes.len())),
                },
                false => {
                    let diff = text_diff(b"", bytes);
                    StatRow {
                        path: pair.path.clone(),
                        added: diff.added,
                        removed: diff.removed,
                        binary: None,
                    }
                }
            },
            (Some((_, bytes)), None) => match xdiff::is_binary(bytes, b"") {
                true => StatRow {
                    path: pair.path.clone(),
                    added: 0,
                    removed: 0,
                    binary: Some((bytes.len(), 0)),
                },
                false => {
                    let diff = text_diff(bytes, b"");
                    StatRow {
                        path: pair.path.clone(),
                        added: diff.added,
                        removed: diff.removed,
                        binary: None,
                    }
                }
            },
            (Some((old_entry, old_bytes)), Some((new_entry, new_bytes))) => {
                if old_entry.mode != new_entry.mode && old_entry.oid == new_entry.oid {
                    StatRow {
                        path: pair.path.clone(),
                        added: 0,
                        removed: 0,
                        binary: None,
                    }
                } else if is_link(old_entry.mode) != is_link(new_entry.mode) {
                    if xdiff::is_binary(old_bytes, new_bytes) {
                        StatRow {
                            path: pair.path.clone(),
                            added: 0,
                            removed: 0,
                            binary: Some((old_bytes.len(), new_bytes.len())),
                        }
                    } else {
                        let away = text_diff(old_bytes, b"");
                        let anew = text_diff(b"", new_bytes);
                        StatRow {
                            path: pair.path.clone(),
                            added: anew.added,
                            removed: away.removed,
                            binary: None,
                        }
                    }
                } else if xdiff::is_binary(old_bytes, new_bytes) {
                    StatRow {
                        path: pair.path.clone(),
                        added: 0,
                        removed: 0,
                        binary: Some((old_bytes.len(), new_bytes.len())),
                    }
                } else {
                    let diff = text_diff(old_bytes, new_bytes);
                    StatRow {
                        path: pair.path.clone(),
                        added: diff.added,
                        removed: diff.removed,
                        binary: None,
                    }
                }
            }
            (None, None) => unreachable!("pairs always have a side"),
        };
        let mut row = row;
        if let Some((from, _)) = &pair.from {
            row.path = crate::stat::rename_name(from, &pair.path);
        }
        rows.push(row);
    }
    rows
}

fn render_stat(pairs: &[Pair], opts: &Options, out: &mut Vec<u8>) {
    let rows = stat_rows(pairs);
    if rows.is_empty() {
        return;
    }
    let shown: Vec<String> = rows.iter().map(|r| show(&r.path, opts.nul)).collect();
    let name_width = shown.iter().map(|s| s.chars().count()).max().unwrap_or(0);
    // The number column holds each text row's count, but a binary row prints the
    // literal "Bin" there instead, so any binary row floors the width at 3 (probed:
    // `| Bin 5 -> 6 bytes` beside `|   2 +-`, and `|  Bin ...` beside a 4-wide count).
    let text_width = rows
        .iter()
        .filter(|r| r.binary.is_none())
        .map(|r| r.added + r.removed)
        .max()
        .unwrap_or(0)
        .to_string()
        .len()
        .max(1);
    let number_width = match rows.iter().any(|r| r.binary.is_some()) {
        true => text_width.max(3),
        false => text_width,
    };
    let graph_width = 80usize.saturating_sub(5 + name_width + number_width);
    let max_total = rows.iter().map(|r| r.added + r.removed).max().unwrap_or(0);
    let (mut added_all, mut removed_all) = (0, 0);
    for (row, name) in rows.iter().zip(&shown) {
        added_all += row.added;
        removed_all += row.removed;
        match row.binary {
            Some((before, after)) => {
                let bin = "Bin";
                push(
                    out,
                    format!(
                        " {name:<name_width$} | {bin:>number_width$} {before} -> {after} bytes\n"
                    ),
                );
            }
            None => {
                let total = row.added + row.removed;
                let (a, d) = scale_graph(row.added, row.removed, max_total, graph_width);
                let mut graph = String::new();
                graph.push_str(&"+".repeat(a));
                graph.push_str(&"-".repeat(d));
                if graph.is_empty() {
                    push(
                        out,
                        format!(" {name:<name_width$} | {total:>number_width$}\n"),
                    );
                } else {
                    push(
                        out,
                        format!(" {name:<name_width$} | {total:>number_width$} {graph}\n"),
                    );
                }
            }
        }
    }
    let files = rows.len();
    let mut summary = format!(" {files} file{} changed", if files == 1 { "" } else { "s" });
    if added_all > 0 || removed_all == 0 {
        let word = if added_all == 1 {
            "insertion(+)"
        } else {
            "insertions(+)"
        };
        summary.push_str(&format!(", {added_all} {word}"));
    }
    if removed_all > 0 || added_all == 0 && removed_all == 0 {
        let word = if removed_all == 1 {
            "deletion(-)"
        } else {
            "deletions(-)"
        };
        summary.push_str(&format!(", {removed_all} {word}"));
    }
    summary.push('\n');
    push(out, summary);
}

/// Scale a graph to the available width, keeping nonzero sides visible.
fn scale_graph(
    added: usize,
    removed: usize,
    max_total: usize,
    graph_width: usize,
) -> (usize, usize) {
    let total = added + removed;
    if total == 0 || max_total <= graph_width || graph_width == 0 {
        return (
            added.min(graph_width),
            removed.min(graph_width.saturating_sub(added.min(graph_width))),
        );
    }
    let mut a = added * graph_width / max_total;
    let mut d = removed * graph_width / max_total;
    if added > 0 && a == 0 {
        a = 1;
    }
    if removed > 0 && d == 0 {
        d = 1;
    }
    while a + d > graph_width && (a > 1 || d > 1) {
        if a >= d && a > 1 {
            a -= 1;
        } else if d > 1 {
            d -= 1;
        } else {
            break;
        }
    }
    (a, d)
}

fn render_numstat(pairs: &[Pair], opts: &Options, out: &mut Vec<u8>) {
    for row in stat_rows(pairs) {
        let path = show(&row.path, opts.nul);
        match row.binary {
            Some(_) => push(out, format!("-\t-\t{path}")),
            None => push(out, format!("{}\t{}\t{path}", row.added, row.removed)),
        }
        out.push(if opts.nul { 0 } else { b'\n' });
    }
}

fn render_name_only(pairs: &[Pair], opts: &Options, out: &mut Vec<u8>) {
    for pair in pairs {
        out.extend_from_slice(show(&pair.path, opts.nul).as_bytes());
        out.push(if opts.nul { 0 } else { b'\n' });
    }
}

fn render_name_status(pairs: &[Pair], opts: &Options, out: &mut Vec<u8>) {
    for pair in pairs {
        if let Some((from, percent)) = &pair.from {
            if opts.nul {
                out.extend_from_slice(format!("R{percent}").as_bytes());
                out.push(0);
                out.extend_from_slice(from.as_bytes());
                out.push(0);
                out.extend_from_slice(pair.path.as_bytes());
                out.push(0);
            } else {
                out.extend_from_slice(
                    format!(
                        "R{percent}\t{}\t{}",
                        show(from, false),
                        show(&pair.path, false)
                    )
                    .as_bytes(),
                );
                out.push(b'\n');
            }
            continue;
        }
        let letter = match (&pair.old, &pair.new) {
            (None, Some(_)) => 'A',
            (Some(_), None) => 'D',
            (Some((old_entry, _)), Some((new_entry, _)))
                if is_link(old_entry.mode) != is_link(new_entry.mode) =>
            {
                'T'
            }
            _ => 'M',
        };
        if opts.nul {
            // `-z` name-status is NUL-separated fields, with no tab at all.
            out.extend_from_slice(format!("{letter}").as_bytes());
            out.push(0);
            out.extend_from_slice(pair.path.as_bytes());
            out.push(0);
        } else {
            out.extend_from_slice(format!("{letter}\t{}", show(&pair.path, false)).as_bytes());
            out.push(b'\n');
        }
    }
}
