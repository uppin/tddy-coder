//! `git apply`: patches onto the work tree, with `--check` for a dry run and `--3way`
//! for a blob-backed three-way fallback. Applies to the work tree only, except `--3way`,
//! which stages its results like real git (conflict stages have no representation in the
//! stub's text index, so a conflict leaves the index alone).

use crate::args::{unsupported, Args, Tok};
use crate::cx::Cx;
use crate::diffs::xdiff::{self, Edit};
use crate::fail::{Fail, R};
use crate::index;
use crate::repo::Repo;
use crate::store::{Kind, Prefix};
use crate::tree::{Flat, MODE_EXEC, MODE_FILE, MODE_LINK};
#[cfg(unix)]
use std::os::unix::ffi::OsStrExt;

pub fn run(cx: &Cx, args: &[String]) -> R<()> {
    let (mut check, mut three_way) = (false, false);
    let mut files: Vec<String> = Vec::new();
    let mut a = Args::new(args);
    while let Some(tok) = a.next() {
        match tok {
            Tok::Long("check", None) => check = true,
            Tok::Long("3way", None) => three_way = true,
            Tok::Pos(path) => files.push(path.to_string()),
            Tok::DashDash => files.extend(a.rest().iter().map(|s| s.to_string())),
            other => return Err(unsupported("apply", other)),
        }
    }
    let mut input: Vec<u8> = Vec::new();
    if files.is_empty() {
        input = cx.stdin();
    } else {
        for file in &files {
            if file == "-" {
                input.extend_from_slice(&cx.stdin());
            } else {
                input.extend_from_slice(&std::fs::read(cx.absolute(file)).map_err(Fail::from)?);
            }
        }
    }
    let patch = parse(&input)?;
    // Outside a repository a plain apply still works (a mirror is just a directory);
    // --3way needs blobs, so it keeps git's refusal there.
    let repo = match Repo::try_discover(cx)? {
        Some(repo) => repo,
        None if !three_way => Repo::no_repo(cx)?,
        None => return Err(Fail::fatal(crate::repo::NOT_A_REPOSITORY)),
    };
    repo.work_tree()?;
    apply_patch(cx, &repo, &patch, check, three_way)
}

/// One file's patch.
struct FilePatch {
    old_path: String,
    new_path: String,
    old_mode: Option<u32>,
    new_mode: Option<u32>,
    is_new: bool,
    is_delete: bool,
    /// The `index` line's old blob, when it names one.
    preimage: Option<String>,
    binary_nocontent: bool,
    /// A `GIT binary patch` body: the forward and reverse sections.
    binary: Option<BinaryPatch>,
    /// The path a rename moves from (`rename from`), when this is a rename.
    rename_from: Option<String>,
    hunks: Vec<Hunk>,
}

/// One `literal` or `delta` section of a binary patch body.
struct BinarySection {
    delta: bool,
    lines: Vec<String>,
}

/// The two sections of a `GIT binary patch` body. Only the forward one is applied;
/// the reverse is parsed so the body is consumed whole.
struct BinaryPatch {
    forward: BinarySection,
    #[allow(dead_code)]
    reverse: BinarySection,
}

/// One `@@` hunk with its lines (the header counts are validated at parse time).
struct Hunk {
    old_start: usize,
    /// `(prefix, content, terminated-in-patch)`.
    lines: Vec<(u8, Vec<u8>, bool)>,
}

fn parse(input: &[u8]) -> R<Vec<FilePatch>> {
    let text = String::from_utf8_lossy(input);
    let mut lines = text.lines().peekable();
    // `str::lines` strips a trailing `\r`; a lone `\r` line ending never occurs in patches.
    let mut files: Vec<FilePatch> = Vec::new();
    // Skip leading garbage? No: anything before the first header is unrecognized input.
    let mut first = true;
    while lines.peek().is_some() {
        let line = lines.peek().unwrap();
        if line.starts_with("diff --git ") {
            files.push(parse_git_file(&mut lines)?);
            first = false;
        } else if line.starts_with("--- ") {
            files.push(parse_plain_file(&mut lines)?);
            first = false;
        } else if line.is_empty() {
            lines.next();
        } else if first && files.is_empty() {
            return Err(Fail::fatal("unrecognized input"));
        } else {
            return Err(Fail::fatal(format!("unrecognized input: {line}")));
        }
    }
    Ok(files)
}

/// Unquote a C-style quoted path (`"a/…"`), or strip the `a/`/`b/` prefix.
fn unpatch_path(text: &str, prefix: &str) -> R<String> {
    let path = match text.strip_prefix('"').and_then(|t| t.strip_suffix('"')) {
        Some(quoted) => unquote(quoted)?,
        None => text.to_string(),
    };
    Ok(path.strip_prefix(prefix).unwrap_or(&path).to_string())
}

fn unquote(text: &str) -> R<String> {
    let mut out: Vec<u8> = Vec::new();
    let bytes = text.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] != b'\\' {
            out.push(bytes[i]);
            i += 1;
            continue;
        }
        i += 1;
        if i >= bytes.len() {
            return Err(Fail::fatal("unrecognized input"));
        }
        match bytes[i] {
            b'a' => out.push(0x07),
            b'b' => out.push(0x08),
            b't' => out.push(b'\t'),
            b'n' => out.push(b'\n'),
            b'v' => out.push(0x0b),
            b'f' => out.push(0x0c),
            b'r' => out.push(b'\r'),
            b'\\' => out.push(b'\\'),
            b'"' => out.push(b'"'),
            d if d.is_ascii_digit() => {
                if i + 2 >= bytes.len() {
                    return Err(Fail::fatal("unrecognized input"));
                }
                let mut value = 0u8;
                for k in 0..3 {
                    let digit = bytes[i + k];
                    if !digit.is_ascii_digit() || digit > b'7' {
                        return Err(Fail::fatal("unrecognized input"));
                    }
                    value = value * 8 + (digit - b'0');
                }
                out.push(value);
                i += 2;
            }
            _ => return Err(Fail::fatal("unrecognized input")),
        }
        i += 1;
    }
    Ok(String::from_utf8_lossy(&out).into_owned())
}

fn parse_git_file(lines: &mut std::iter::Peekable<std::str::Lines>) -> R<FilePatch> {
    let header = lines.next().unwrap();
    let rest = header.strip_prefix("diff --git ").unwrap();
    let (old_raw, new_raw) = split_git_paths(rest)?;
    let (mut old_path, mut new_path) = (unpatch_path(old_raw, "a/")?, unpatch_path(new_raw, "b/")?);
    let (mut old_mode, mut new_mode) = (None, None);
    let (mut is_new, mut is_delete) = (false, false);
    let mut preimage: Option<String> = None;
    let mut binary_nocontent = false;
    let mut binary: Option<BinaryPatch> = None;
    let mut rename_from: Option<String> = None;
    let mut hunks: Vec<Hunk> = Vec::new();
    // A `--- ` line is this file's own minus the first time; a second one starts a new
    // plain-format file after this one (a binary file has no minus at all).
    let mut saw_minus = false;
    while let Some(line) = lines.peek() {
        if line.starts_with("diff --git ")
            || (line.starts_with("--- ") && (saw_minus || binary_nocontent))
        {
            break;
        }
        let line = lines.next().unwrap();
        if let Some(mode) = line.strip_prefix("old mode ") {
            old_mode = Some(parse_mode(mode)?);
        } else if let Some(mode) = line.strip_prefix("new mode ") {
            new_mode = Some(parse_mode(mode)?);
        } else if let Some(mode) = line.strip_prefix("new file mode ") {
            new_mode = Some(parse_mode(mode)?);
            is_new = true;
        } else if let Some(mode) = line.strip_prefix("deleted file mode ") {
            old_mode = Some(parse_mode(mode)?);
            is_delete = true;
        } else if let Some(index) = line.strip_prefix("index ") {
            let hashes = index.split_whitespace().next().unwrap_or("");
            if let Some((old_hash, _)) = hashes.split_once("..") {
                if !old_hash.chars().all(|c| c == '0') && !old_hash.is_empty() {
                    preimage = Some(old_hash.to_string());
                }
            }
        } else if line.starts_with("--- ") {
            saw_minus = true;
            let path = unpatch_path(line.strip_prefix("--- ").unwrap().trim(), "a/")?;
            if path != "/dev/null" {
                old_path = path;
            }
        } else if line.starts_with("+++ ") {
            let path = unpatch_path(line.strip_prefix("+++ ").unwrap().trim(), "b/")?;
            if path != "/dev/null" {
                new_path = path;
            }
        } else if line.starts_with("@@ ") {
            hunks.push(parse_hunk(line, lines)?);
        } else if line.starts_with("Binary files ") {
            binary_nocontent = true;
        } else if line.starts_with("GIT binary patch") {
            binary = Some(parse_binary_patch(lines)?);
        } else if let Some(path) = line.strip_prefix("rename from ") {
            let path = unquote_if(path)?;
            old_path = path.clone();
            rename_from = Some(path);
        } else if let Some(path) = line.strip_prefix("rename to ") {
            new_path = unquote_if(path)?;
        } else if line.starts_with("copy from ") || line.starts_with("copy to ") {
            return Err(Fail::refuse("copies in patches are not in the contract"));
        } else if line.starts_with("similarity index ") || line.starts_with("dissimilarity index ")
        {
            // The rename header lines and content carry the whole story.
        } else if line.is_empty() {
            // A blank line ends the file's headers; the next file starts after it.
            break;
        } else {
            return Err(Fail::fatal(format!("unrecognized input: {line}")));
        }
    }
    Ok(FilePatch {
        old_path,
        new_path,
        old_mode,
        new_mode,
        is_new,
        is_delete,
        preimage,
        binary_nocontent,
        binary,
        rename_from,
        hunks,
    })
}

/// Read the two sections after a `GIT binary patch` line.
fn parse_binary_patch(lines: &mut std::iter::Peekable<std::str::Lines>) -> R<BinaryPatch> {
    let mut sections = Vec::new();
    for _ in 0..2 {
        let header = lines
            .next()
            .ok_or_else(|| Fail::fatal("unrecognized input"))?;
        let (delta, rest) = if let Some(rest) = header.strip_prefix("literal ") {
            (false, rest)
        } else if let Some(rest) = header.strip_prefix("delta ") {
            (true, rest)
        } else {
            return Err(Fail::fatal(format!("unrecognized input: {header}")));
        };
        if rest.trim().parse::<usize>().is_err() {
            return Err(Fail::fatal(format!("unrecognized input: {header}")));
        }
        let mut body = Vec::new();
        while let Some(line) = lines.peek() {
            if line.is_empty() {
                break;
            }
            body.push(lines.next().unwrap().to_string());
        }
        if lines.peek() == Some(&"") {
            lines.next();
        }
        sections.push(BinarySection { delta, lines: body });
    }
    let mut sections = sections.into_iter();
    Ok(BinaryPatch {
        forward: sections.next().unwrap(),
        reverse: sections.next().unwrap(),
    })
}

/// Unquote a C-style quoted path, or return it unchanged (`rename from/to` carry no prefix).
fn unquote_if(path: &str) -> R<String> {
    match path.strip_prefix('"').and_then(|t| t.strip_suffix('"')) {
        Some(quoted) => unquote(quoted),
        None => Ok(path.trim().to_string()),
    }
}

/// A `---`/`+++` patch without `diff --git` headers.
fn parse_plain_file(lines: &mut std::iter::Peekable<std::str::Lines>) -> R<FilePatch> {
    let minus = lines.next().unwrap();
    let old_raw = minus["--- ".len()..].trim();
    let plus = lines
        .next()
        .ok_or_else(|| Fail::fatal("unrecognized input"))?;
    let plus = plus
        .strip_prefix("+++ ")
        .ok_or_else(|| Fail::fatal("unrecognized input"))?;
    let plus = plus.trim();
    let (old_path, new_path, is_new, is_delete) = match (old_raw, plus) {
        ("/dev/null", n) => (unpatch_path(n, "b/")?, unpatch_path(n, "b/")?, true, false),
        (o, "/dev/null") => (unpatch_path(o, "a/")?, unpatch_path(o, "a/")?, false, true),
        (o, n) => (unpatch_path(o, "a/")?, unpatch_path(n, "b/")?, false, false),
    };
    let mut hunks: Vec<Hunk> = Vec::new();
    while let Some(line) = lines.peek() {
        if !line.starts_with("@@ ") {
            break;
        }
        let line = lines.next().unwrap();
        hunks.push(parse_hunk(line, lines)?);
    }
    Ok(FilePatch {
        old_path,
        new_path,
        old_mode: None,
        new_mode: None,
        is_new,
        is_delete,
        preimage: None,
        binary_nocontent: false,
        binary: None,
        rename_from: None,
        hunks,
    })
}

fn split_git_paths(rest: &str) -> R<(&str, &str)> {
    // Paths are `a/x b/y`, possibly C-quoted (`"a/x y" "b/x y"`).
    let rest = rest.trim();
    if let Some(quoted) = rest.strip_prefix('"') {
        let end = find_unescaped_quote(quoted).ok_or_else(|| Fail::fatal("unrecognized input"))?;
        let first = &rest[..end + 2];
        let second = rest[end + 2..].trim_start();
        if !second.starts_with('"') || !second.ends_with('"') {
            return Err(Fail::fatal("unrecognized input"));
        }
        Ok((first, second))
    } else {
        rest.split_once(' ')
            .ok_or_else(|| Fail::fatal("unrecognized input"))
    }
}

fn find_unescaped_quote(text: &str) -> Option<usize> {
    let bytes = text.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'\\' {
            i += 2;
            continue;
        }
        if bytes[i] == b'"' {
            return Some(i);
        }
        i += 1;
    }
    None
}

fn parse_mode(text: &str) -> R<u32> {
    u32::from_str_radix(text.trim(), 8)
        .map_err(|_| Fail::fatal(format!("unrecognized input: {text}")))
}

fn parse_hunk(header: &str, lines: &mut std::iter::Peekable<std::str::Lines>) -> R<Hunk> {
    let header = header
        .strip_prefix("@@ ")
        .ok_or_else(|| Fail::fatal("unrecognized input"))?;
    let (ranges, _) = header
        .split_once(" @@")
        .ok_or_else(|| Fail::fatal("unrecognized input"))?;
    let (old_range, new_range) = ranges
        .split_once(' ')
        .ok_or_else(|| Fail::fatal("unrecognized input"))?;
    let parse_range = |text: &str| -> R<(usize, usize)> {
        let numbers = text[1..].split(',').collect::<Vec<_>>();
        let start: usize = numbers[0]
            .parse()
            .map_err(|_| Fail::fatal("unrecognized input"))?;
        let len = match numbers.as_slice() {
            [_] => 1,
            [_, len] => len.parse().map_err(|_| Fail::fatal("unrecognized input"))?,
            _ => return Err(Fail::fatal("unrecognized input")),
        };
        Ok((start, len))
    };
    let (old_start, old_len) = parse_range(old_range)?;
    let (_, new_len) = parse_range(new_range)?;
    // Hunk lines: context/deletion/addition plus `\ No newline` markers for the line above.
    let mut hunk_lines: Vec<(u8, Vec<u8>, bool)> = Vec::new();
    let (mut old_count, mut new_count) = (0, 0);
    while old_count < old_len || new_count < new_len {
        let line = lines
            .next()
            .ok_or_else(|| Fail::fatal("unrecognized input"))?;
        if line == "\\ No newline at end of file" {
            let last = hunk_lines
                .last_mut()
                .ok_or_else(|| Fail::fatal("unrecognized input"))?;
            last.2 = false;
            continue;
        }
        let (prefix, content) = line
            .as_bytes()
            .split_first()
            .ok_or_else(|| Fail::fatal("unrecognized input"))?;
        match prefix {
            b' ' => {
                old_count += 1;
                new_count += 1;
            }
            b'-' => old_count += 1,
            b'+' => new_count += 1,
            _ => return Err(Fail::fatal(format!("unrecognized input: {line}"))),
        }
        hunk_lines.push((*prefix, content.to_vec(), true));
    }
    // Trailing markers (for the last line) belong to this hunk, not the next file.
    while lines.peek() == Some(&"\\ No newline at end of file") {
        lines.next();
        let last = hunk_lines
            .last_mut()
            .ok_or_else(|| Fail::fatal("unrecognized input"))?;
        last.2 = false;
    }
    let new_count = hunk_lines.iter().filter(|(p, _, _)| *p != b'-').count();
    if old_count != old_len || new_count != new_len {
        return Err(Fail::fatal("corrupt patch"));
    }
    Ok(Hunk {
        old_start,
        lines: hunk_lines,
    })
}

/// One file's computed result, before anything is written.
enum Outcome {
    /// New worktree bytes (`None` deletes the file), with the mode to set.
    Write {
        bytes: Option<Vec<u8>>,
        mode: Option<u32>,
    },
    /// A `--3way` conflict: worktree bytes with markers.
    Conflict {
        bytes: Vec<u8>,
    },
    /// Nothing changes (a mode-only patch also chmods; see `mode`).
    ModeOnly {
        mode: u32,
    },
    Noop,
}

/// A binary patch's postimage: the forward section read against the preimage.
fn binary_content(binary: &BinaryPatch, preimage: &[u8]) -> R<Vec<u8>> {
    let body: Vec<&str> = binary.forward.lines.iter().map(String::as_str).collect();
    let raw = crate::diffs::binpatch::decode_payload(&body)?;
    match binary.forward.delta {
        true => crate::diffs::binpatch::apply_delta(preimage, &raw),
        false => Ok(raw),
    }
}

fn apply_patch(cx: &Cx, repo: &Repo, patch: &[FilePatch], check: bool, three_way: bool) -> R<()> {
    let mut index = index::load(repo)?;
    // Phase 1: compute every file's result; hard errors abort before any write.
    let mut done: Vec<Done> = Vec::new();
    let mut errors: Vec<String> = Vec::new();
    let mut conflicted: Vec<String> = Vec::new();
    for file in patch {
        let path = match file.is_delete {
            true => file.old_path.clone(),
            false => file.new_path.clone(),
        };
        let source = file.rename_from.clone().unwrap_or_else(|| path.clone());
        let current = read_worktree(repo, &source)?;
        let indexed = index.get(&source).cloned();
        let indexed_bytes = match &indexed {
            Some(entry) => Some(indexed_blob(repo, entry)?),
            None => None,
        };
        // In a repository the work file must be what the index holds; a plain
        // directory (no repository) has no index to match.
        if repo.in_repo && current != indexed_bytes {
            errors.push(format!("error: {path}: does not match index"));
            continue;
        }
        if let Some(old_mode) = file.old_mode {
            if worktree_mode(repo, &path)? != Some(old_mode) {
                errors.push(format!("error: {path}: patch does not apply"));
                continue;
            }
        }
        if let Some(binary) = &file.binary {
            let preimage = current.clone().unwrap_or_default();
            let postimage = binary_content(binary, &preimage)?;
            if file.is_delete && !postimage.is_empty() {
                errors.push(format!("error: {path}: patch does not apply"));
                continue;
            }
            done.push(Done {
                path: path.clone(),
                outcome: Outcome::Write {
                    bytes: match file.is_delete {
                        true => None,
                        false => Some(postimage),
                    },
                    mode: file.new_mode,
                },
                is_new: file.is_new,
                new_mode: file.new_mode,
                rename_from: file.rename_from.clone(),
            });
            continue;
        }
        if file.is_new {
            if current.is_some() {
                errors.push(format!(
                    "error: {path}: already exists in working directory"
                ));
                continue;
            }
            if indexed.is_some() {
                errors.push(format!("error: {path}: already exists in index"));
                continue;
            }
            match apply_hunks(&[], &file.hunks) {
                Some(bytes) => done.push(Done {
                    path,
                    outcome: Outcome::Write {
                        bytes: Some(bytes),
                        mode: file.new_mode,
                    },
                    is_new: true,
                    new_mode: file.new_mode,
                    rename_from: file.rename_from.clone(),
                }),
                None => errors.push(format!("error: {path}: patch does not apply")),
            }
            continue;
        }
        if file.binary_nocontent {
            errors.push(format!(
                "error: cannot apply binary patch to '{path}' without full index line"
            ));
            errors.push(format!("error: {path}: patch does not apply"));
            continue;
        }
        if file.hunks.is_empty() {
            if let Some(from) = &file.rename_from {
                match current.clone() {
                    Some(bytes) => done.push(Done {
                        path: path.clone(),
                        outcome: Outcome::Write {
                            bytes: Some(bytes),
                            mode: file.new_mode,
                        },
                        is_new: false,
                        new_mode: file.new_mode,
                        rename_from: Some(from.clone()),
                    }),
                    None => errors.push(format!("error: {path}: does not exist in index")),
                }
                continue;
            }
            // A mode-only change (or an empty block): chmod, no content.
            if let Some(mode) = file.new_mode {
                if current.is_none() {
                    errors.push(format!("error: {path}: does not exist in index"));
                    continue;
                }
                done.push(Done {
                    path,
                    outcome: Outcome::ModeOnly { mode },
                    is_new: false,
                    new_mode: Some(mode),
                    rename_from: file.rename_from.clone(),
                });
            } else {
                done.push(Done {
                    path,
                    outcome: Outcome::Noop,
                    is_new: false,
                    new_mode: None,
                    rename_from: file.rename_from.clone(),
                });
            }
            continue;
        }
        let current = match current {
            Some(bytes) => bytes,
            None => {
                errors.push(format!("error: {path}: does not exist in index"));
                continue;
            }
        };
        let current_lines = xdiff::split_lines(&current);
        match apply_hunks(&current_lines, &file.hunks) {
            Some(bytes) => {
                let preimage = preimage_blob(repo, file)?;
                if three_way && preimage.is_none() {
                    cx.err("error: repository lacks the necessary blob to perform 3-way merge.\n");
                    cx.err("Falling back to direct application...\n");
                }
                if three_way && preimage.is_some() {
                    cx.err(&format!("Applied patch to '{path}' cleanly.\n"));
                }
                let bytes = match file.is_delete {
                    true if bytes.is_empty() => None,
                    true => {
                        errors.push(format!("error: {path}: patch does not apply"));
                        continue;
                    }
                    false => Some(bytes),
                };
                done.push(Done {
                    path,
                    outcome: Outcome::Write {
                        bytes,
                        mode: file.new_mode,
                    },
                    is_new: false,
                    new_mode: file.new_mode,
                    rename_from: file.rename_from.clone(),
                });
            }
            None if three_way => match three_way_merge(repo, file, &current)? {
                Some((bytes, false)) => {
                    cx.err(&format!("Applied patch to '{path}' cleanly.\n"));
                    done.push(Done {
                        path,
                        outcome: Outcome::Write {
                            bytes: Some(bytes),
                            mode: file.new_mode,
                        },
                        is_new: false,
                        new_mode: file.new_mode,
                        rename_from: file.rename_from.clone(),
                    });
                }
                Some((bytes, true)) => {
                    cx.err(&format!("Applied patch to '{path}' with conflicts.\n"));
                    cx.err(&format!("U {path}\n"));
                    cx.err(&format!("error: path '{path}' is unmerged\n"));
                    conflicted.push(path.clone());
                    done.push(Done {
                        path,
                        outcome: Outcome::Conflict { bytes },
                        is_new: false,
                        new_mode: None,
                        rename_from: file.rename_from.clone(),
                    });
                }
                None => {
                    cx.err("error: repository lacks the necessary blob to perform 3-way merge.\n");
                    cx.err("Falling back to direct application...\n");
                    errors.push(format!("error: {path}: patch does not apply"));
                }
            },
            None => {
                errors.push(format!("error: {path}: patch does not apply"));
            }
        }
    }
    if !errors.is_empty() {
        for error in &errors {
            cx.err(&format!("{error}\n"));
        }
        return Err(Fail::Silent(1));
    }
    if check {
        return match conflicted.is_empty() {
            true => Ok(()),
            false => Err(Fail::Silent(1)),
        };
    }
    // Phase 2: write everything.
    for d in &done {
        write_outcome(cx, repo, &mut index, d, three_way)?;
        if let (Some(from), Outcome::Write { .. }) = (&d.rename_from, &d.outcome) {
            if *from != d.path {
                let old = repo.work_tree()?.join(from);
                if old.exists() || std::fs::symlink_metadata(&old).is_ok() {
                    std::fs::remove_file(&old).map_err(Fail::from)?;
                }
                if three_way {
                    index.remove(from);
                }
            }
        }
    }
    if three_way {
        index::save(repo, &index)?;
    }
    match conflicted.is_empty() {
        true => Ok(()),
        false => Err(Fail::Silent(1)),
    }
}

/// The worktree file's bytes (a symlink reads as its target), or `None` when missing.
fn read_worktree(repo: &Repo, path: &str) -> R<Option<Vec<u8>>> {
    let full = repo.work_tree()?.join(path);
    match std::fs::symlink_metadata(&full) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(Fail::from(e)),
        Ok(meta) if meta.file_type().is_symlink() => Ok(Some(
            std::fs::read_link(&full)
                .map_err(Fail::from)?
                .as_os_str()
                .as_encoded_bytes()
                .to_vec(),
        )),
        Ok(meta) if meta.is_dir() => Ok(None),
        Ok(_) => Ok(Some(std::fs::read(&full).map_err(Fail::from)?)),
    }
}

/// The worktree path's git mode, when it is a file or symlink.
fn worktree_mode(repo: &Repo, path: &str) -> R<Option<u32>> {
    let full = repo.work_tree()?.join(path);
    let Ok(meta) = std::fs::symlink_metadata(&full) else {
        return Ok(None);
    };
    if meta.file_type().is_symlink() {
        return Ok(Some(MODE_LINK));
    }
    if meta.is_dir() {
        return Ok(None);
    }
    #[cfg(unix)]
    let mode = match std::os::unix::fs::PermissionsExt::mode(&meta.permissions()) & 0o111 {
        0 => MODE_FILE,
        _ => MODE_EXEC,
    };
    #[cfg(not(unix))]
    let mode = MODE_FILE;
    Ok(Some(mode))
}

fn indexed_blob(repo: &Repo, entry: &crate::tree::Entry) -> R<Vec<u8>> {
    let object = repo.store.get(&entry.oid)?;
    if object.kind != Kind::Blob {
        return Err(Fail::fatal(format!("object {} is not a blob", entry.oid)));
    }
    Ok(object.body)
}

/// The `index` line's old blob, when it names one that exists.
fn preimage_blob(repo: &Repo, file: &FilePatch) -> R<Option<Vec<u8>>> {
    let Some(hash) = &file.preimage else {
        return Ok(None);
    };
    let oid = match repo.store.resolve_prefix(hash)? {
        Prefix::Unique(oid) => oid,
        Prefix::Missing => return Ok(None),
        Prefix::Ambiguous => {
            return Err(Fail::fatal(format!("short object ID {hash} is ambiguous")))
        }
    };
    let object = repo.store.get(&oid)?;
    match object.kind == Kind::Blob {
        true => Ok(Some(object.body)),
        false => Ok(None),
    }
}

/// Apply `hunks` to `current`, trying the stated position first and searching on failure.
fn apply_hunks(current: &[xdiff::Line], hunks: &[Hunk]) -> Option<Vec<u8>> {
    let mut lines: Vec<(Vec<u8>, bool)> = current
        .iter()
        .map(|l| (l.bytes.to_vec(), l.terminated))
        .collect();
    let mut shift: isize = 0;
    for hunk in hunks {
        let stated = hunk.old_start.saturating_sub(1) as isize + shift;
        let at = match try_at(&lines, hunk, stated) {
            Some(at) => at,
            None => find_hunk(&lines, hunk)?,
        };
        shift = at as isize - hunk.old_start.saturating_sub(1) as isize;
        let mut next: Vec<(Vec<u8>, bool)> = Vec::with_capacity(lines.len() + hunk.lines.len());
        next.extend(lines[..at].iter().cloned());
        for (prefix, content, terminated) in &hunk.lines {
            match prefix {
                b' ' | b'+' => next.push((content.clone(), *terminated)),
                _ => {}
            }
        }
        let old_consumed = hunk.lines.iter().filter(|(p, _, _)| *p != b'+').count();
        next.extend(lines[at + old_consumed..].iter().cloned());
        lines = next;
    }
    let mut out: Vec<u8> = Vec::new();
    for (i, (bytes, terminated)) in lines.iter().enumerate() {
        out.extend_from_slice(bytes);
        if *terminated || i + 1 < lines.len() {
            out.push(b'\n');
        }
    }
    Some(out)
}

/// Whether `hunk`'s old lines match at `at` (content and termination).
fn try_at(lines: &[(Vec<u8>, bool)], hunk: &Hunk, at: isize) -> Option<usize> {
    if at < 0 {
        return None;
    }
    let at = at as usize;
    let mut pos = at;
    for (prefix, content, terminated) in &hunk.lines {
        match prefix {
            b'+' => {}
            _ => {
                let (bytes, term) = lines.get(pos)?;
                if bytes != content || term != terminated {
                    return None;
                }
                pos += 1;
            }
        }
    }
    Some(at)
}

/// The first position where `hunk`'s old lines match, searching forward from the start.
fn find_hunk(lines: &[(Vec<u8>, bool)], hunk: &Hunk) -> Option<usize> {
    let old_count = hunk.lines.iter().filter(|(p, _, _)| *p != b'+').count();
    if lines.len() < old_count {
        return None;
    }
    (0..=lines.len() - old_count).find(|at| try_at(lines, hunk, *at as isize).is_some())
}

/// A `--3way` fallback: merge the patched preimage into the worktree file. `None` when the
/// preimage blob is missing; the flag is whether the merge conflicted.
fn three_way_merge(repo: &Repo, file: &FilePatch, current: &[u8]) -> R<Option<(Vec<u8>, bool)>> {
    let Some(base) = preimage_blob(repo, file)? else {
        return Ok(None);
    };
    let base_lines = xdiff::split_lines(&base);
    let theirs = apply_hunks(&base_lines, &file.hunks)
        .ok_or_else(|| Fail::fatal(format!("error: {}: patch does not apply", file.new_path)))?;
    Ok(Some(merge3(&base, current, &theirs)))
}

/// One side's change: the base span it replaces and its replacement lines.
struct Span {
    /// Base range `[start, end)`; empty for a pure insertion at a gap.
    start: usize,
    end: usize,
    replacement: Vec<(Vec<u8>, bool)>,
}

/// Merge `ours` and `theirs` against `base`, with `ours`/`theirs` conflict markers. Change
/// spans that overlap or abut join one unit; equal replacements merge cleanly.
fn merge3(base: &[u8], ours: &[u8], theirs: &[u8]) -> (Vec<u8>, bool) {
    merge3_labeled(base, ours, theirs, "ours", "theirs")
}

/// [`merge3`] with the marker labels named, as `git merge` writes them (`HEAD`, the merged
/// ref). Also the content engine of the merge family's tree merge.
pub(crate) fn merge3_labeled(
    base: &[u8],
    ours: &[u8],
    theirs: &[u8],
    our_label: &str,
    their_label: &str,
) -> (Vec<u8>, bool) {
    let base_lines = xdiff::split_lines(base);
    let ours_lines = xdiff::split_lines(ours);
    let theirs_lines = xdiff::split_lines(theirs);
    let spans_o = change_spans(&base_lines, &ours_lines);
    let spans_t = change_spans(&base_lines, &theirs_lines);
    // Walk both span lists, joining overlapping-or-abutting spans into units.
    let mut merged: Vec<(Vec<u8>, bool)> = Vec::new();
    let mut conflicted = false;
    let (mut i, mut j, mut pos) = (0, 0, 0);
    while i < spans_o.len() || j < spans_t.len() {
        let next_o = spans_o.get(i);
        let next_t = spans_t.get(j);
        let first_is_ours = match (next_o, next_t) {
            (Some(o), Some(t)) => (o.start, o.end) <= (t.start, t.end),
            (Some(_), None) => true,
            (None, Some(_)) => false,
            (None, None) => unreachable!(),
        };
        // One unit: the first span plus everything touching it, from either side.
        let (mut start, mut end) = match first_is_ours {
            true => (spans_o[i].start, spans_o[i].end),
            false => (spans_t[j].start, spans_t[j].end),
        };
        let mut touched_o = first_is_ours;
        let mut touched_t = !first_is_ours;
        loop {
            let mut grew = false;
            while i < spans_o.len() && spans_o[i].start <= end && spans_o[i].end >= start {
                start = start.min(spans_o[i].start);
                end = end.max(spans_o[i].end);
                touched_o = true;
                grew = true;
                i += 1;
            }
            while j < spans_t.len() && spans_t[j].start <= end && spans_t[j].end >= start {
                start = start.min(spans_t[j].start);
                end = end.max(spans_t[j].end);
                touched_t = true;
                grew = true;
                j += 1;
            }
            if !grew {
                break;
            }
        }
        // Base lines before the unit pass through.
        for line in &base_lines[pos..start] {
            merged.push((line.bytes.to_vec(), line.terminated));
        }
        let ours_content = side_content(&base_lines, &spans_o, start, end);
        let theirs_content = side_content(&base_lines, &spans_t, start, end);
        match (touched_o, touched_t) {
            (true, false) => merged.extend(ours_content),
            (false, true) => merged.extend(theirs_content),
            _ if ours_content == theirs_content => merged.extend(ours_content),
            _ => {
                conflicted = true;
                merged.push((format!("<<<<<<< {our_label}").into_bytes(), true));
                merged.extend(ours_content.into_iter().map(|(b, _)| (b, true)));
                merged.push((b"=======".to_vec(), true));
                merged.extend(theirs_content.into_iter().map(|l| (l.0, true)));
                merged.push((format!(">>>>>>> {their_label}").into_bytes(), true));
            }
        }
        pos = end;
    }
    for line in &base_lines[pos..] {
        merged.push((line.bytes.to_vec(), line.terminated));
    }
    // Every line but the last is terminated; the last keeps its origin flag.
    let mut out: Vec<u8> = Vec::new();
    for (i, (bytes, terminated)) in merged.iter().enumerate() {
        out.extend_from_slice(bytes);
        if *terminated || i + 1 < merged.len() {
            out.push(b'\n');
        }
    }
    (out, conflicted)
}

/// Maximal changed runs of `base` into `new`, with their replacements.
fn change_spans(base: &[xdiff::Line], new: &[xdiff::Line]) -> Vec<Span> {
    let script = xdiff::diff_script(base, new);
    let mut spans: Vec<Span> = Vec::new();
    let mut k = 0;
    while k < script.len() {
        if script[k].0 == Edit::Eq {
            k += 1;
            continue;
        }
        let start = script[k].1;
        let mut replacement: Vec<(Vec<u8>, bool)> = Vec::new();
        let mut end = start;
        while k < script.len() && script[k].0 != Edit::Eq {
            match script[k].0 {
                Edit::Del => end = script[k].1 + 1,
                Edit::Ins => {
                    let line = &new[script[k].2];
                    replacement.push((line.bytes.to_vec(), line.terminated));
                }
                Edit::Eq => unreachable!(),
            }
            k += 1;
        }
        spans.push(Span {
            start,
            end,
            replacement,
        });
    }
    spans
}

/// A side's lines for `base[start..end]`: its spans' replacements stitched over the span.
fn side_content(
    base: &[xdiff::Line],
    spans: &[Span],
    start: usize,
    end: usize,
) -> Vec<(Vec<u8>, bool)> {
    let mut out: Vec<(Vec<u8>, bool)> = Vec::new();
    let mut pos = start;
    for span in spans {
        if span.end <= start || span.start >= end {
            continue;
        }
        for line in &base[pos..span.start.max(start)] {
            out.push((line.bytes.to_vec(), line.terminated));
        }
        out.extend(span.replacement.iter().cloned());
        pos = span.end.min(end);
    }
    for line in &base[pos..end] {
        out.push((line.bytes.to_vec(), line.terminated));
    }
    out
}

/// One computed file result, before anything is written.
struct Done {
    path: String,
    outcome: Outcome,
    is_new: bool,
    new_mode: Option<u32>,
    /// The path a rename moves from, removed once the new path is written.
    rename_from: Option<String>,
}

fn write_outcome(cx: &Cx, repo: &Repo, index: &mut Flat, done: &Done, three_way: bool) -> R<()> {
    let _ = cx;
    let work_tree = repo.work_tree()?.to_path_buf();
    let full = work_tree.join(&done.path);
    match &done.outcome {
        Outcome::Noop => {}
        Outcome::ModeOnly { mode } => {
            set_mode(&full, *mode)?;
            if three_way {
                if let Some(entry) = index.get_mut(&done.path) {
                    entry.mode = *mode;
                }
            }
        }
        Outcome::Conflict { bytes } => {
            write_file(&full, bytes)?;
        }
        Outcome::Write { bytes, mode } => match bytes {
            Some(bytes) => {
                if let Some(parent) = full.parent() {
                    std::fs::create_dir_all(parent).map_err(Fail::from)?;
                }
                let mode = mode.unwrap_or(MODE_FILE);
                if mode == MODE_LINK {
                    if full.exists() || std::fs::symlink_metadata(&full).is_ok() {
                        std::fs::remove_file(&full).map_err(Fail::from)?;
                    }
                    #[cfg(unix)]
                    std::os::unix::fs::symlink(std::ffi::OsStr::from_bytes(bytes), &full)
                        .map_err(Fail::from)?;
                    #[cfg(not(unix))]
                    return Err(Fail::refuse("symlinks are not supported on this platform"));
                } else {
                    write_file(&full, bytes)?;
                    if done.is_new {
                        set_mode(&full, if mode == MODE_EXEC { 0o755 } else { 0o644 })?;
                    } else if let Some(mode) = done.new_mode {
                        set_mode(&full, if mode == MODE_EXEC { 0o755 } else { 0o644 })?;
                    }
                }
                if three_way {
                    let oid = repo.store.write(Kind::Blob, bytes)?;
                    let entry_mode = match mode {
                        m if m == MODE_EXEC => MODE_EXEC,
                        m if m == MODE_LINK => MODE_LINK,
                        _ => index.get(&done.path).map(|e| e.mode).unwrap_or(MODE_FILE),
                    };
                    index.insert(
                        done.path.clone(),
                        crate::tree::Entry {
                            mode: entry_mode,
                            oid,
                        },
                    );
                }
            }
            None => {
                if full.exists() || std::fs::symlink_metadata(&full).is_ok() {
                    std::fs::remove_file(&full).map_err(Fail::from)?;
                }
                if three_way {
                    index.remove(&done.path);
                }
            }
        },
    }
    Ok(())
}

fn write_file(full: &std::path::Path, bytes: &[u8]) -> R<()> {
    if std::fs::symlink_metadata(full).is_ok_and(|m| m.file_type().is_symlink()) {
        std::fs::remove_file(full).map_err(Fail::from)?;
    }
    std::fs::write(full, bytes).map_err(Fail::from)
}

#[cfg(unix)]
fn set_mode(full: &std::path::Path, mode: u32) -> R<()> {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(full, std::fs::Permissions::from_mode(mode)).map_err(Fail::from)
}

#[cfg(not(unix))]
fn set_mode(_full: &std::path::Path, _mode: u32) -> R<()> {
    Ok(())
}
