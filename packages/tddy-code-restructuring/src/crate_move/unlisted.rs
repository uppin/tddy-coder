//! The workspace crates a package's `Cargo.toml` declares and its build file does not list.
//!
//! Where the workspace builds with Bazel the build file decides what the code may name. A manifest may
//! declare more: the package of an implementation stands in there for an interface, which has no manifest.

use std::collections::BTreeSet;

use super::bazel_deps::{build_file_at, declaring_calls, dependencies_of, read, Table};
use super::manifest_edits::{declared_path, normalized};
use super::{build_file, Result};
use crate::registry::Workspace;
use crate::rust_build::MODULE_FILE;

/// The crates of a package the build does not give it, by extern name.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct Unlisted {
    for_code: BTreeSet<String>,
    for_tests: BTreeSet<String>,
}

impl Unlisted {
    /// Those of the package at `directory`, whose `Cargo.toml` is `manifest`. None in a workspace that does
    /// not build with Bazel, or for a package whose build file has no crate rule.
    ///
    /// # Errors
    ///
    /// Refuses when a build file is there and cannot be read.
    pub(crate) fn of(workspace: &Workspace<'_>, directory: &str, manifest: &str) -> Result<Self> {
        if read(workspace, MODULE_FILE)?.is_none() {
            return Ok(Self::default());
        }
        let Some((_, text)) = build_file_at(workspace, directory)? else {
            return Ok(Self::default());
        };
        if declaring_calls(&text, "deps").is_empty() {
            return Ok(Self::default());
        }

        let listed = packages_listed(&text, &["deps", "proc_macro_deps"]);
        let listed_for_tests = packages_listed(&text, &["dev_deps"]);
        let mut unlisted = Self::default();
        for dependency in dependencies_of(manifest) {
            let Some(path) = declared_path(&dependency.line) else {
                continue;
            };
            let at = normalized(&format!("{directory}/{path}"));
            let name = dependency.name.replace('-', "_");
            if listed.contains(&at) || dependency.table == Table::Build {
                continue;
            }
            if !listed_for_tests.contains(&at) {
                unlisted.for_tests.insert(name.clone());
            }
            unlisted.for_code.insert(name);
        }
        Ok(unlisted)
    }

    /// Whether the build leaves `name` out for the package's tests (`in_test`) or its other code.
    pub(crate) fn has(&self, name: &str, in_test: bool) -> bool {
        match in_test {
            true => self.for_tests.contains(name),
            false => self.for_code.contains(name),
        }
    }
}

/// The directories of the packages whose labels the crate rule of `text` lists in `attributes`.
fn packages_listed(text: &str, attributes: &[&'static str]) -> BTreeSet<String> {
    let calls = build_file::calls(text);
    attributes
        .iter()
        .flat_map(|attribute| declaring_calls(text, attribute))
        .flat_map(|(index, attribute)| build_file::labels_of(text, &calls[index], attribute))
        .filter_map(|label| {
            let package = label.strip_prefix("//")?;
            Some(package.split(':').next().unwrap_or(package).to_string())
        })
        .collect()
}
