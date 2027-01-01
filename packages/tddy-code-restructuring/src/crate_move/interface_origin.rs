//! A module that leaves an interface (`api/`): what the crate it leaves declares, and the interfaces that
//! go on naming it.
//!
//! An interface has no manifest. Its build file names its dependencies, a registry crate by its name
//! alone, and the manifest of the crate around it has the version and the features. So the manifest an
//! interface would have is read from the two together, and everything that reads the origin's manifest
//! reads that one.

use std::collections::{BTreeMap, BTreeSet};

use super::bazel_deps::{build_file_at, dependencies_of, joined, read, Added, Table};
use super::build_file;
use super::contract_crates::{interface_at, CarriedInterfaces, INTERFACE_RULE};
use super::dependents::NamedIn;
use super::destination::{declared_package_name, Destination};
use super::interface_destination::{is_entry_of, listing, lists, FOR_CODE, FOR_TESTS};
use super::manifest_edits::{package_line, re_anchored, relative_from};
use super::{malformed, Result};
use crate::registry::Workspace;

/// The crate the interface at `dir` belongs to.
pub(super) fn crate_around(dir: &str) -> &str {
    dir.strip_suffix("/api").unwrap_or(dir)
}

/// The manifest that declares the dependencies of `krate`: its own, or for an interface that of the
/// crate around it.
pub(super) fn declaring_manifest(krate: &Destination) -> String {
    let dir = match krate.is_an_interface() {
        true => crate_around(&krate.dir),
        false => &krate.dir,
    };
    joined(dir, "Cargo.toml")
}

/// The manifest of `krate`, with its paths relative to `krate`'s directory; for an interface, the one it
/// would have.
///
/// # Errors
///
/// Refuses when the manifest or the build file cannot be read.
pub(super) fn manifest_of(workspace: &Workspace<'_>, krate: &Destination) -> Result<String> {
    if krate.is_an_interface() {
        return Ok(declarations_of(workspace, krate)?.manifest);
    }
    workspace.read(&declaring_manifest(krate))
}

/// The registry crates the build file of the interface `krate` lists and the manifest around it has no
/// line for, by extern name. None for a crate.
///
/// # Errors
///
/// Refuses as [`manifest_of`] does.
pub(super) fn listed_without_a_line(
    workspace: &Workspace<'_>,
    krate: &Destination,
) -> Result<BTreeSet<String>> {
    match krate.is_an_interface() {
        true => Ok(declarations_of(workspace, krate)?.without_a_line),
        false => Ok(BTreeSet::new()),
    }
}

/// What an interface's build file declares, as a manifest says it.
struct Declarations {
    manifest: String,
    /// The registry crates it lists that nothing gives a line for.
    without_a_line: BTreeSet<String>,
}

fn declarations_of(workspace: &Workspace<'_>, interface: &Destination) -> Result<Declarations> {
    let around = workspace.read(&declaring_manifest(interface))?;
    let declared = dependencies_of(&around);
    let text = build_file_at(workspace, &interface.dir)?.map_or(String::new(), |(_, text)| text);
    let listed = |attribute: &str| -> Vec<String> {
        build_file::calls(&text)
            .iter()
            .filter(|call| call.rule == INTERFACE_RULE)
            .flat_map(|call| build_file::labels_of(&text, call, attribute))
            .collect()
    };

    let mut without_a_line = BTreeSet::new();
    let mut registry_lines = |attributes: &[&str]| -> BTreeSet<String> {
        let mut lines = BTreeSet::new();
        for entry in attributes.iter().flat_map(|attribute| listed(attribute)) {
            match line_of_the_entry(&declared, &entry) {
                Some(line) => lines.insert(line),
                None => without_a_line.insert(extern_name_of_the_entry(&entry)),
            };
        }
        lines
    };
    let mut lines = registry_lines(&FOR_CODE);
    let dev_lines = registry_lines(&[FOR_TESTS]);
    for label in listed("deps") {
        lines.extend(line_of_the_label(workspace, interface, &declared, &label)?);
    }

    let mut manifest = format!("[package]\nname = \"{}\"\n", interface.package);
    for key in ["version", "edition"] {
        if let Some(line) = package_line(&around, key) {
            manifest.push_str(&format!("{line}\n"));
        }
    }
    for (table, lines) in [("dependencies", lines), ("dev-dependencies", dev_lines)] {
        manifest.push_str(&format!("\n[{table}]\n"));
        manifest.extend(lines.into_iter().map(|line| format!("{line}\n")));
    }
    Ok(Declarations {
        manifest,
        without_a_line,
    })
}

/// The line `declared` has for the registry crate a build file lists as `entry`.
fn line_of_the_entry(declared: &BTreeSet<Added>, entry: &str) -> Option<String> {
    declared
        .iter()
        .filter(|found| found.table != Table::Build)
        .find(|found| is_entry_of(entry, &found.name))
        .map(|found| found.line.clone())
}

/// The extern name of the crate listed as `entry`: `thiserror` for `thiserror-2.0.18`.
fn extern_name_of_the_entry(entry: &str) -> String {
    let versioned = entry.rsplit_once('-').filter(|(_, version)| {
        version.contains('.') && version.starts_with(|first: char| first.is_ascii_digit())
    });
    versioned.map_or(entry, |(name, _)| name).replace('-', "_")
}

/// The line for the workspace crate `label` names, its path relative to `interface`: that of the crate
/// around the interface, which may give features, or its path alone. `None` for an interface, which has
/// no manifest to point at, and for a label of anything else.
fn line_of_the_label(
    workspace: &Workspace<'_>,
    interface: &Destination,
    declared: &BTreeSet<Added>,
    label: &str,
) -> Result<Option<String>> {
    let Some(path) = label.strip_prefix("//") else {
        return Ok(None);
    };
    let directory = path.split(':').next().unwrap_or(path);
    if interface_at(workspace, label)?.is_some() {
        return Ok(None);
    }
    let manifest = read(workspace, &joined(directory, "Cargo.toml"))?.unwrap_or_default();
    let Some(package) = declared_package_name(&manifest) else {
        return Ok(None);
    };
    let line = declared
        .iter()
        .filter(|found| found.table != Table::Build)
        .find(|found| found.name == package)
        .map(|found| re_anchored(&found.line, crate_around(&interface.dir), &interface.dir));
    Ok(Some(line.unwrap_or_else(|| {
        format!(
            "{package} = {{ path = \"{}\" }}",
            relative_from(&interface.dir, directory)
        )
    })))
}

/// The build file of each interface that goes on naming what `carried` takes to a crate, listing that
/// crate by `label`, with its path and its text before.
///
/// # Errors
///
/// Refuses an interface whose tests alone name it, and one with no build file.
pub(super) fn naming_the_destination(
    workspace: &Workspace<'_>,
    carried: &CarriedInterfaces,
    label: impl Fn() -> Result<String>,
) -> Result<BTreeMap<String, (Option<String>, String)>> {
    let mut build_files = BTreeMap::new();
    for (directory, named_in) in &carried.named_by_interfaces {
        let (path, before) = build_file_at(workspace, directory)?
            .ok_or_else(|| malformed(format!("`{directory}` has no BUILD.bazel")))?;
        let after = listing_the_destination(&path, &before, label()?, *named_in)?;
        build_files.insert(path, (Some(before), after));
    }
    Ok(build_files)
}

/// `text`, the build file `path` of an interface that names the destination, listing its `label`.
///
/// # Errors
///
/// Refuses where only the interface's tests name it and its code does not depend on it: the rule takes no
/// workspace crate for tests.
pub(super) fn listing_the_destination(
    path: &str,
    text: &str,
    label: String,
    named_in: NamedIn,
) -> Result<String> {
    if named_in == NamedIn::TestsOnly && !lists(text, "deps", &label) {
        return Err(malformed(format!(
            "once the module has moved, only tests of the interface name `{label}`, and {path} has no \
             attribute for a workspace crate that only tests use — move those tests out of the \
             interface first"
        )));
    }
    Ok(listing(text, "deps", label))
}
