//! The other packages that compile a file of a package.
//!
//! A tests-only package beside a crate (`<crate>/whole/<part>`) includes the crate's test support with
//! `#[path = "../../../tests/support/mod.rs"]`, so what that file names must be a crate of both.
//!
//! Only packages **below** the file's own are looked at, which is where those packages are. A file another
//! package includes from elsewhere is the compile gate's to report.

use std::collections::BTreeMap;
use std::path::Path;

use super::build_file::strings_in;
use super::cluster::rust_files_under;
use super::manifest_edits::{members_list, normalized};
use super::source_scan::items_of_module;
use super::Result;
use crate::registry::Workspace;

/// The directories of the workspace's packages below `directory` that compile `file`, each with whether
/// only its tests do.
///
/// # Errors
///
/// Refuses when the workspace's manifest or a source of such a package cannot be read.
pub(crate) fn packages_sharing(
    workspace: &Workspace<'_>,
    directory: &str,
    file: &str,
) -> Result<BTreeMap<String, bool>> {
    let root = workspace.read("Cargo.toml")?;
    let members = members_list(&root).map_or("", |members| &root[members]);
    let below = format!("{directory}/");

    let mut sharing = BTreeMap::new();
    for member in strings_in(members) {
        if !member.starts_with(&below) {
            continue;
        }
        for (part, in_test) in [("src", false), ("tests", true)] {
            let sources = format!("{member}/{part}");
            for source in rust_files_under(workspace.fs, workspace.root, &sources) {
                if includes(&source, &workspace.read(&source)?, file) {
                    let only_tests = sharing.entry(member.clone()).or_insert(true);
                    *only_tests &= in_test;
                }
            }
        }
    }
    Ok(sharing)
}

/// Whether the file at `source`, holding `text`, places a module with `#[path]` at `file` or at a `mod.rs`
/// whose directory holds it.
fn includes(source: &str, text: &str, file: &str) -> bool {
    if !text.contains("#[path") {
        return false;
    }
    let directory = Path::new(source).parent().unwrap_or_else(|| Path::new(""));
    items_of_module(text)
        .children
        .into_iter()
        .filter_map(|child| child.path)
        .map(|path| normalized(&directory.join(path).to_string_lossy()))
        .any(|included| {
            included == file
                || included
                    .strip_suffix("mod.rs")
                    .is_some_and(|directory| file.starts_with(directory))
        })
}
