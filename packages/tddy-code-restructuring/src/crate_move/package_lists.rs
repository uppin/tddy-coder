//! The lists of packages a workspace's root build file keeps, and what a crate move that creates a
//! package adds to them.
//!
//! Bazel builds a package wherever it is, so one missing from a list builds: what misses it is the
//! flat-dependency guard, and the tests that read the workspace as cargo sees it. A crate directly
//! under `packages/` is named once, in the list the others are made from. A part of a crate, in a
//! directory below it, is named in each.

use std::ops::Range;

use super::bazel_deps::{build_file_at, read};
use super::build_file;
use super::new_crate::{NewCrate, Seeded};
use super::Result;
use crate::registry::Workspace;
use crate::rust_build::MODULE_FILE;

/// The crates directly under `packages/`, each named like its directory. The other lists include it.
const CRATES: &str = "_ON_BAZEL";
/// The packages the flat-dependency guard reads.
const GUARDED_PACKAGES: &str = "FLAT_DEPENDENCY_PACKAGES";
/// The target that holds what cargo reads of every crate.
const CARGO_FILES: &str = "workspace-cargo-files";

/// The root build file with the Cargo crate `creation` makes in its lists. None when it has no list
/// to add it to.
pub(super) fn with_the_crate(
    workspace: &Workspace<'_>,
    creation: &NewCrate,
) -> Result<Option<Seeded>> {
    let NewCrate { dir, package } = creation;
    changed(workspace, dir, |root, below| {
        if below == package {
            return in_order(root, below);
        }
        let label = format!("//packages/{below}:{package}-cargo-files");
        let siblings = format!("//packages/{}/", crate_above(below));
        let listed = match cargo_files(root) {
            Some(list) => beside(root, list, &siblings, &label),
            None => root.to_string(),
        };
        guarding(&listed, below)
    })
}

/// The root build file with the interface at `dir`, which cargo does not see, in the list the
/// flat-dependency guard reads. None when it has no such list.
pub(super) fn with_the_interface(workspace: &Workspace<'_>, dir: &str) -> Result<Option<Seeded>> {
    changed(workspace, dir, guarding)
}

/// The root build file after `listing` has written the package at `dir`, given as its path below
/// `packages/`, into it.
fn changed(
    workspace: &Workspace<'_>,
    dir: &str,
    listing: impl Fn(&str, &str) -> String,
) -> Result<Option<Seeded>> {
    let Some(below) = dir.strip_prefix("packages/") else {
        return Ok(None);
    };
    if read(workspace, MODULE_FILE)?.is_none() {
        return Ok(None);
    }
    let Some((path, text)) = build_file_at(workspace, "")? else {
        return Ok(None);
    };
    let listed = listing(&text, below);
    Ok((listed != text).then(|| Seeded::changed(path, listed, text)))
}

/// The crate the package at `below` is a part of.
fn crate_above(below: &str) -> &str {
    below.split('/').next().unwrap_or(below)
}

/// `root` with the package at `below` in the list the flat-dependency guard reads.
fn guarding(root: &str, below: &str) -> String {
    match assigned(root, GUARDED_PACKAGES) {
        Some(list) => beside(root, list, &format!("{}/", crate_above(below)), below),
        None => root.to_string(),
    }
}

/// `root` with `name` in the list of crates, after the last name that sorts before it.
fn in_order(root: &str, name: &str) -> String {
    let Some(list) = assigned(root, CRATES) else {
        return root.to_string();
    };
    let at = after_the_last(root, &list, |entry| entry < name).unwrap_or(list.start);
    with_entry(root, at, "    ", name)
}

/// `root` with `entry` in `list`, after the last one that starts with `siblings`, or at its end.
fn beside(root: &str, list: Range<usize>, siblings: &str, entry: &str) -> String {
    let at = after_the_last(root, &list, |held| held.starts_with(siblings)).unwrap_or(list.end);
    let first = root[list].lines().find(|line| entry_of(line).is_some());
    let indent = first.map_or("    ", |line| &line[..line.len() - line.trim_start().len()]);
    with_entry(root, at, indent, entry)
}

fn with_entry(root: &str, at: usize, indent: &str, entry: &str) -> String {
    format!("{}{indent}\"{entry}\",\n{}", &root[..at], &root[at..])
}

/// Where the line of the last entry of `list` that `is_before` holds for ends.
fn after_the_last(
    root: &str,
    list: &Range<usize>,
    is_before: impl Fn(&str) -> bool,
) -> Option<usize> {
    let mut offset = list.start;
    let mut found = None;
    for line in root[list.clone()].split_inclusive('\n') {
        offset += line.len();
        if entry_of(line).is_some_and(&is_before) {
            found = Some(offset);
        }
    }
    found
}

/// The string `line` of a list holds, when it holds one and nothing before it.
fn entry_of(line: &str) -> Option<&str> {
    line.trim_start().strip_prefix('"')?.split('"').next()
}

/// The lines of the list `name = [...]` at the top level of `root`.
fn assigned(root: &str, name: &str) -> Option<Range<usize>> {
    let assignment = format!("{name} =");
    let mut offset = 0;
    for line in root.split_inclusive('\n') {
        if line.starts_with(&assignment) {
            return lines_of_the_list(root, offset..root.len());
        }
        offset += line.len();
    }
    None
}

/// The lines of the list `srcs` of the target that holds what cargo reads.
fn cargo_files(root: &str) -> Option<Range<usize>> {
    let calls = build_file::calls(root);
    let held =
        |call: &&build_file::Call| build_file::name_of(root, call).as_deref() == Some(CARGO_FILES);
    let body = calls.iter().find(held)?.body.clone();
    let srcs = body.start + root[body.clone()].find("srcs = [")?;
    lines_of_the_list(root, srcs..body.end)
}

/// The lines between the first bracket that ends a line of `within` and the line that closes it: a list
/// written one entry to a line, the only kind an entry is added to.
fn lines_of_the_list(root: &str, within: Range<usize>) -> Option<Range<usize>> {
    let opening = root[within.clone()].lines().next()?;
    if !opening.ends_with('[') {
        return None;
    }
    let start = within.start + opening.len() + 1;
    let mut offset = start;
    for line in root[start..within.end].split_inclusive('\n') {
        if line.trim_start().starts_with(']') {
            return Some(start..offset);
        }
        offset += line.len();
    }
    None
}
