//! The crates only a build file can declare: the interfaces (`:api`) of the workspace's packages.
//!
//! An interface is a Bazel target with no manifest of its own, so no `Cargo.toml` names one. The
//! `BUILD.bazel` of a package does, by label, and the crate behind the label is what the
//! `tddy_rust_api` call at it says: `<crate_name>_api`. A crate that has a manifest is not looked for
//! here: its manifests stay the one place that declares it.

use std::collections::{BTreeMap, BTreeSet};

use super::bazel_deps::{build_file_at, declaring_calls, read};
use super::build_file;
use super::destination::Destination;
use super::manifest_edits::declares_dependency_in_either_table;
use super::manifest_edits::target_tables::declares_dependency_in_any_table;
use super::{malformed, Result};
use crate::registry::Workspace;
use crate::rust_build::MODULE_FILE;
use crate::RestructureError;

/// The rule that declares an interface.
const INTERFACE_RULE: &str = "tddy_rust_api";

/// The interfaces a package's build file lists, each crate name with the label it is listed by.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct ContractCrates {
    /// Those of `deps`, and the package's own.
    for_code: BTreeMap<String, String>,
    /// Those of `dev_deps`.
    for_tests: BTreeMap<String, String>,
}

impl ContractCrates {
    /// The interfaces the package at `directory` may name. None in a workspace that does not build
    /// with Bazel, or for a package with no build file.
    ///
    /// # Errors
    ///
    /// Refuses when a build file is there and cannot be read.
    pub(crate) fn of(workspace: &Workspace<'_>, directory: &str) -> Result<Self> {
        if read(workspace, MODULE_FILE)?.is_none() {
            return Ok(Self::default());
        }
        let Some((_, text)) = build_file_at(workspace, directory)? else {
            return Ok(Self::default());
        };
        let mut for_code = listed(workspace, &text, "deps")?;
        if has_an_interface(&text) {
            let own = format!("//{directory}/api");
            if let Some(name) = interface_at(workspace, &own)? {
                for_code.insert(name, own);
            }
        }
        Ok(ContractCrates {
            for_code,
            for_tests: listed(workspace, &text, "dev_deps")?,
        })
    }

    /// Whether `name` is one of these interfaces.
    pub(crate) fn declares(&self, name: &str) -> bool {
        self.label_of(name, true).is_some()
    }

    /// The label of `name`, as the package's tests (`in_test`) or its other code may depend on it.
    fn label_of(&self, name: &str, in_test: bool) -> Option<&String> {
        let for_tests = || self.for_tests.get(name).filter(|_| in_test);
        self.for_code.get(name).or_else(for_tests)
    }
}

/// The interfaces the crate rule of `text` lists in `attribute`.
fn listed(
    workspace: &Workspace<'_>,
    text: &str,
    attribute: &'static str,
) -> Result<BTreeMap<String, String>> {
    let calls = build_file::calls(text);
    let mut found = BTreeMap::new();
    for (index, attribute) in declaring_calls(text, attribute) {
        for label in build_file::labels_of(text, &calls[index], attribute) {
            if let Some(name) = interface_at(workspace, &label)? {
                found.insert(name, label);
            }
        }
    }
    Ok(found)
}

/// Whether the crate rule of `text` says its package has an interface beside it.
fn has_an_interface(text: &str) -> bool {
    let calls = build_file::calls(text);
    declaring_calls(text, "deps")
        .into_iter()
        .any(|(index, _)| build_file::is_true(text, &calls[index], "has_api"))
}

/// The crate name of the interface `label` names, `None` when it names something else.
fn interface_at(workspace: &Workspace<'_>, label: &str) -> Result<Option<String>> {
    let Some(path) = label.strip_prefix("//") else {
        return Ok(None);
    };
    let directory = match path.split_once(':') {
        Some((directory, "api")) => directory,
        None if path.ends_with("/api") => path,
        _ => return Ok(None),
    };
    let Some((_, text)) = build_file_at(workspace, directory)? else {
        return Ok(None);
    };
    Ok(build_file::calls(&text)
        .iter()
        .filter(|call| call.rule == INTERFACE_RULE)
        .find_map(|call| build_file::string_of(&text, call, "crate_name"))
        .map(|name| format!("{name}_api")))
}

/// The labels a move adds to its destination's build file, which no manifest edit implies.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct CarriedInterfaces {
    /// The destination's directory.
    pub(crate) directory: String,
    pub(crate) deps: BTreeSet<String>,
    pub(crate) dev_deps: BTreeSet<String>,
}

impl CarriedInterfaces {
    /// Each label the package at `directory` gains, with the attribute it goes in.
    pub(crate) fn into_package(&self, directory: &str) -> Vec<(&'static str, String)> {
        if directory != self.directory {
            return Vec::new();
        }
        let listed = |attribute: &'static str, labels: &BTreeSet<String>| {
            let labels: Vec<String> = labels.iter().cloned().collect();
            labels.into_iter().map(move |label| (attribute, label))
        };
        listed("deps", &self.deps)
            .chain(listed("dev_deps", &self.dev_deps))
            .collect()
    }
}

/// What code crossing from `origin` to `destination` may name that only a build file declares.
pub(crate) struct Crossing {
    origin_manifest: String,
    origin: ContractCrates,
    destination: ContractCrates,
    carried: CarriedInterfaces,
}

impl Crossing {
    /// # Errors
    ///
    /// Refuses when the origin's manifest or a build file cannot be read.
    pub(crate) fn between(
        workspace: &Workspace<'_>,
        origin: &Destination,
        destination: &Destination,
    ) -> Result<Self> {
        Ok(Crossing {
            origin_manifest: workspace.read(&format!("{}/Cargo.toml", origin.dir))?,
            origin: ContractCrates::of(workspace, &origin.dir)?,
            destination: ContractCrates::of(workspace, &destination.dir)?,
            carried: CarriedInterfaces {
                directory: destination.dir.clone(),
                ..CarriedInterfaces::default()
            },
        })
    }

    /// Whether `name`, which the moved code names — `in_test` when only test code does — is declared
    /// by the origin's build file and not its manifest. Its label is carried unless the destination
    /// lists it already.
    pub(crate) fn carries(&mut self, name: &str, in_test: bool) -> bool {
        if declares_dependency_in_any_table(&self.origin_manifest, name) {
            return false;
        }
        let Some(label) = self.origin.label_of(name, in_test) else {
            return false;
        };
        if self.destination.label_of(name, in_test).is_none() {
            let into = match in_test {
                true => &mut self.carried.dev_deps,
                false => &mut self.carried.deps,
            };
            into.insert(label.clone());
        }
        true
    }

    /// Whether `name` is a crate the origin declares: in either plain table of its manifest, or as an
    /// interface in its build file.
    pub(crate) fn origin_declares(&self, name: &str) -> bool {
        declares_dependency_in_either_table(&self.origin_manifest, name)
            || self.origin.declares(name)
    }

    /// The labels every [`carries`](Self::carries) so far adds to the destination.
    pub(crate) fn carried(self) -> CarriedInterfaces {
        self.carried
    }
}

/// The refusal of a move whose `moved` code (`module`, `test`) names `name`, which the `origin` it leaves
/// does not declare: in its manifest or, where Bazel builds it, its build file.
pub(crate) fn undeclared(
    workspace: &Workspace<'_>,
    moved: &str,
    name: &str,
    origin: &Destination,
) -> RestructureError {
    let build_file = read(workspace, MODULE_FILE).and_then(|module| match module {
        Some(_) => build_file_at(workspace, &origin.dir),
        None => Ok(None),
    });
    let manifest = format!("{}/Cargo.toml", origin.dir);
    let declared_by_none = match build_file {
        Ok(Some((path, _))) => format!("neither {manifest} nor {path} declares"),
        Ok(None) => format!("{manifest} does not declare"),
        Err(unreadable) => return unreadable,
    };
    malformed(format!(
        "the moved {moved} names `{name}`, which {declared_by_none} — there is nothing to carry across"
    ))
}
