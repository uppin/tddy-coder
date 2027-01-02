//! What a move into an interface declares: an interface (`api/`) is a Bazel target with no manifest,
//! so what the moved code names goes to its own build file, and what names the moved code gets its
//! label there.

use std::collections::{BTreeMap, BTreeSet};

use super::bazel_deps::{
    declaration_of, dependencies_of, joined, read, with_build_files, Added, BuildFile, Manifests,
    Table,
};
use super::build_file;
use super::contract_crates::{undeclared, ContractCrates, Crossing, INTERFACE_RULE};
use super::dependents::{Dependents, NamedIn};
use super::interface_origin::{listing_the_destination, manifest_of};
use super::manifest_edits::members_list;
use super::{malformed, moving, Result};
use crate::edit::{FileEdit, WorkspaceEdit};
use crate::registry::Workspace;

/// The attributes of an interface's rule that list registry crates.
pub(super) const FOR_CODE: [&str; 2] = ["crates", "proc_macro_crates"];
pub(super) const FOR_TESTS: &str = "dev_crates";

/// The crates the moved code names, and the directories of the crates that will name it.
pub(super) struct Naming {
    pub(super) crates: BTreeSet<String>,
    /// Those only its test code names.
    pub(super) dev_crates: BTreeSet<String>,
    pub(super) dependents: Dependents,
}

/// The build file edits of `moving`, whose destination is an interface.
///
/// # Errors
///
/// Refuses a crate no attribute of the interface's rule can be said to take, and a dependent with no
/// rule to list the interface in.
pub(super) fn declared(
    workspace: &Workspace<'_>,
    moving: &moving::Move,
    naming: Naming,
) -> Result<Vec<FileEdit>> {
    let interface = &moving.destination;
    let mut build_files = BTreeMap::new();
    let (path, before) = build_file_of(workspace, &interface.dir)?;
    let after = with_the_crates_of(
        workspace,
        moving,
        &path,
        &before,
        naming.crates,
        naming.dev_crates,
    )?;
    build_files.insert(path, (Some(before), after));

    let label = format!("//{}:api", interface.dir);
    for (dependent, named_in) in naming.dependents.that_are_interfaces() {
        let (path, before) = build_file_of(workspace, dependent)?;
        let after = listing_the_destination(&path, &before, label.clone(), named_in)?;
        build_files.insert(path, (Some(before), after));
    }
    for (dependent, named_in) in naming.dependents.with_a_manifest() {
        let listed = ContractCrates::of(workspace, dependent)?;
        let (attribute, declared) = match named_in {
            NamedIn::Code => ("deps", listed.declares_for_code(&interface.extern_name)),
            NamedIn::TestsOnly => ("dev_deps", listed.declares(&interface.extern_name)),
        };
        if declared {
            continue;
        }
        let file = BuildFile::of(workspace, &Manifests::default(), dependent, "", false)?;
        let text = file.declaring(&[(attribute, label.clone())])?;
        build_files.insert(file.path, (file.before, text));
    }
    Ok(with_build_files(WorkspaceEdit::default(), build_files).changes)
}

/// Refuses a move into an interface of a module that names the crate it leaves: an interface depends on
/// no implementation, whoever goes on naming the module. Another interface is none.
pub(super) fn refuse_an_edge_to_the_implementation(
    moving: &moving::Move,
    origin_paths: &[String],
) -> Result<()> {
    let between_interfaces = moving.origin.is_an_interface();
    if !moving.destination.is_an_interface() || between_interfaces || origin_paths.is_empty() {
        return Ok(());
    }
    Err(malformed(format!(
        "`{}` names `{}` ({}), and `{}` is an interface, which depends on no implementation — move \
         what those paths reach into an interface first",
        moving.source,
        moving.origin.package,
        origin_paths.join(", "),
        moving.destination.dir,
    )))
}

fn build_file_of(workspace: &Workspace<'_>, directory: &str) -> Result<(String, String)> {
    super::bazel_deps::build_file_at(workspace, directory)?
        .ok_or_else(|| malformed(format!("`{directory}` has no BUILD.bazel")))
}

/// The interface's build file `before`, listing what the moved code names.
fn with_the_crates_of(
    workspace: &Workspace<'_>,
    moving: &moving::Move,
    path: &str,
    before: &str,
    crates: BTreeSet<String>,
    dev_crates: BTreeSet<String>,
) -> Result<String> {
    let mut text = before.to_string();
    let mut crossing = Crossing::between(workspace, &moving.origin, &moving.destination)?;
    let in_manifests = crossing.left_to_manifests(workspace, crates, false)?;
    let in_manifests_for_tests = crossing.left_to_manifests(workspace, dev_crates, true)?;
    let carried = crossing.carried();
    for label in carried.deps {
        text = listing(&text, "deps", label);
    }
    for name in in_manifests {
        let (attribute, entry) = listed_for_code(workspace, moving, path, &name)?;
        text = listing(&text, attribute, entry);
    }
    for label in carried.dev_deps {
        refuse_unless_listed(&text, path, &label)?;
    }
    for name in in_manifests_for_tests {
        match found_at_the_origin(workspace, moving, &name)? {
            (_, Some((_, label))) => refuse_unless_listed(&text, path, &label)?,
            (dependency, None) => {
                let entry =
                    registry_entry(workspace, &dependency, path, &[FOR_TESTS, FOR_CODE[0]])?;
                if !lists(&text, FOR_CODE[0], &entry.1) {
                    text = listing(&text, FOR_TESTS, entry.1);
                }
            }
        }
    }
    Ok(text)
}

/// The attribute and the entry for the crate `name`, which the moved code names outside its tests.
fn listed_for_code(
    workspace: &Workspace<'_>,
    moving: &moving::Move,
    path: &str,
    name: &str,
) -> Result<(&'static str, String)> {
    match found_at_the_origin(workspace, moving, name)? {
        (_, Some(("deps", label))) => Ok(("deps", label)),
        (_, Some((_, label))) => Err(malformed(format!(
            "the moved module names `{name}`, and {path} has no attribute for `{label}`, a macro \
             crate of this workspace"
        ))),
        (dependency, None) => registry_entry(workspace, &dependency, path, &FOR_CODE),
    }
}

/// The line that declares `name` in the origin's manifest, and the attribute and label it has when it
/// is a crate of this workspace.
fn found_at_the_origin(
    workspace: &Workspace<'_>,
    moving: &moving::Move,
    name: &str,
) -> Result<(Added, Option<(&'static str, String)>)> {
    let origin = &moving.origin;
    let manifest = manifest_of(workspace, origin)?;
    let declared = dependencies_of(&manifest)
        .into_iter()
        .filter(|found| found.table != Table::Build)
        .find(|found| found.name.replace('-', "_") == name)
        .ok_or_else(|| undeclared(workspace, "module", name, origin))?;
    let as_code = Added {
        table: Table::Dependencies,
        ..declared
    };
    let label = declaration_of(workspace, &Manifests::default(), &origin.dir, &as_code)?;
    Ok((as_code, label))
}

/// How the workspace's interfaces list the registry crate `dependency` in one of `attributes`. Nothing
/// in a manifest says whether a crate is a macro crate, or by which name Bazel has it when the
/// workspace resolves two versions: an interface that builds does.
///
/// # Errors
///
/// Refuses a crate no interface lists, and one they list differently where the origin's requirement
/// does not pick one.
fn registry_entry(
    workspace: &Workspace<'_>,
    dependency: &Added,
    path: &str,
    attributes: &[&'static str],
) -> Result<(&'static str, String)> {
    let name = &dependency.name;
    let mut found = BTreeSet::new();
    for text in interfaces_of(workspace)? {
        for call in build_file::calls(&text) {
            for attribute in attributes.iter().filter(|_| call.rule == INTERFACE_RULE) {
                let entries = build_file::labels_of(&text, &call, attribute);
                let of_the_crate = entries.into_iter().filter(|entry| is_entry_of(entry, name));
                found.extend(of_the_crate.map(|entry| (*attribute, entry)));
            }
        }
    }
    if found
        .iter()
        .map(|(_, entry)| entry)
        .collect::<BTreeSet<_>>()
        .len()
        > 1
    {
        let required = required_version(workspace, dependency)?;
        found.retain(|(_, entry)| {
            let version = entry.strip_prefix(&format!("{name}-")).unwrap_or_default();
            version == required || version.starts_with(&format!("{required}."))
        });
    }
    let mut entries = found.iter();
    match (entries.next(), entries.next()) {
        (Some(entry), None) => Ok(entry.clone()),
        (Some(entry), Some(other)) if entry.1 == other.1 => Ok(entry.clone()),
        _ => {
            let places: Vec<String> = attributes.iter().map(|one| format!("`{one}`")).collect();
            Err(malformed(format!(
                "the moved module names `{name}`, and the workspace's interfaces do not say how {path} \
                 lists it: none does, or they differ — add it there first, in {}",
                places.join(" or "),
            )))
        }
    }
}

/// Whether `entry` names the crate `name`, alone or with a version: `thiserror`, `thiserror-2.0.18`.
pub(super) fn is_entry_of(entry: &str, name: &str) -> bool {
    entry.strip_prefix(name).is_some_and(|rest| {
        let version = rest.strip_prefix('-').unwrap_or_default();
        rest.is_empty() || version.starts_with(|first: char| first.is_ascii_digit())
    })
}

/// The version `dependency` asks for, from the workspace's table when its line says so. Empty when it
/// names none, which is the version of no entry.
fn required_version(workspace: &Workspace<'_>, dependency: &Added) -> Result<String> {
    let root = read(workspace, "Cargo.toml")?.unwrap_or_default();
    let in_the_workspace = dependencies_of(&root)
        .into_iter()
        .find(|found| found.name == dependency.name)
        .filter(|_| dependency.line.contains("workspace"));
    let line = in_the_workspace.map_or(dependency.line.clone(), |found| found.line);
    let value = match line.split_once("version") {
        Some((_, after)) => after,
        None => line.split_once('=').map_or("", |(_, after)| after),
    };
    let quoted = value.split('"').nth(1).unwrap_or_default();
    Ok(quoted.trim_start_matches(['^', '=', '~', ' ']).to_string())
}

/// The build file of each interface beside a member of the workspace.
fn interfaces_of(workspace: &Workspace<'_>) -> Result<Vec<String>> {
    let root = read(workspace, "Cargo.toml")?.unwrap_or_default();
    let members = members_list(&root).map_or("", |members| &root[members]);
    let mut found = Vec::new();
    for member in members.split('"').skip(1).step_by(2) {
        let interface = joined(member, "api");
        found
            .extend(super::bazel_deps::build_file_at(workspace, &interface)?.map(|(_, text)| text));
    }
    Ok(found)
}

/// `text` with `entry` in `attribute` of its interface rule.
pub(super) fn listing(text: &str, attribute: &str, entry: String) -> String {
    let calls = build_file::calls(text);
    match calls.iter().position(|call| call.rule == INTERFACE_RULE) {
        Some(index) => build_file::with_labels(text, index, attribute, &[entry]),
        None => text.to_string(),
    }
}

/// Whether the interface rule of `text` has `entry` in `attribute` already.
pub(super) fn lists(text: &str, attribute: &str, entry: &str) -> bool {
    listing(text, attribute, entry.to_string()) == text
}

/// Refuses `label`, a workspace crate only the moved module's tests name, unless the interface's code
/// depends on it: its rule takes registry crates for tests, and no others.
fn refuse_unless_listed(text: &str, path: &str, label: &str) -> Result<()> {
    if lists(text, "deps", label) {
        return Ok(());
    }
    Err(malformed(format!(
        "only the tests of the moved module name `{label}`, and {path} has no attribute for a \
         workspace crate that only tests use — move those tests out of the module first"
    )))
}
