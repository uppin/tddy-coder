//! The regex scan a co-located subagent's `GREP` runs over the codebase, through the filesystem
//! port.

use regex::Regex;

/// Scan `path` — a file, a directory walked recursively, or the working directory when no path
/// was named — for `re`, as the raw rg-shaped match events [`grep_file`] pushes. The same scan
/// `grep_limited`'s Local arm runs;
/// [`grep_context::with_local_windows`](super::grep_context::with_local_windows) decorates its
/// output when the call asked for context.
pub(super) fn scan_local(
    fs: &dyn tddy_fs_contract::Fs,
    re: &Regex,
    path: Option<&str>,
) -> Vec<serde_json::Value> {
    let mut matches: Vec<serde_json::Value> = Vec::new();
    let search_path = path.unwrap_or(".");
    let is_file = fs
        .metadata_follow(std::path::Path::new(search_path))
        .map(|m| m.kind == tddy_fs_contract::FsKind::File)
        .unwrap_or(false);
    if is_file {
        grep_file(fs, re, search_path, &mut matches);
    } else {
        grep_dir(fs, re, search_path, &mut matches);
    }
    matches
}

fn grep_file(
    fs: &dyn tddy_fs_contract::Fs,
    re: &Regex,
    path: &str,
    matches: &mut Vec<serde_json::Value>,
) {
    let Ok(content) = fs.read_to_string(std::path::Path::new(path)) else {
        return;
    };
    for (i, line) in content.lines().enumerate() {
        if re.is_match(line) {
            matches.push(serde_json::json!({
                "type": "match",
                "data": {
                    "path": { "text": path },
                    "line_number": i + 1,
                    "lines": { "text": line }
                }
            }));
        }
    }
}

fn grep_dir(
    fs: &dyn tddy_fs_contract::Fs,
    re: &Regex,
    dir: &str,
    matches: &mut Vec<serde_json::Value>,
) {
    let Ok(entries) = fs.read_dir(std::path::Path::new(dir)) else {
        return;
    };
    for path in entries {
        let Some(path_str) = path.to_str() else {
            continue;
        };
        match fs.metadata(&path).map(|m| m.kind) {
            Ok(tddy_fs_contract::FsKind::File) => grep_file(fs, re, path_str, matches),
            Ok(tddy_fs_contract::FsKind::Dir) => grep_dir(fs, re, path_str, matches),
            _ => continue,
        }
    }
}
