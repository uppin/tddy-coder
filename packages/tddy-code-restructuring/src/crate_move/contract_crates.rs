//! The crates only a build file can declare: the interfaces (`:api`) of the workspace's packages.
//!
//! An interface is a Bazel target with no manifest of its own, so no `Cargo.toml` names one. The
//! `BUILD.bazel` of a package does, by label, and the crate behind the label is what the
//! `tddy_rust_api` call at it says: `<crate_name>_api`. A crate that has a manifest is not looked for
//! here: its manifests stay the one place that declares it.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use super::bazel_deps::{build_file_at, declaring_calls, dependencies_of, joined, read, Table};
use super::build_file;
use super::dependents::NamedIn;
use super::destination::Destination;
use super::manifest_edits::target_tables::declares_dependency_in_any_table;
use super::manifest_edits::{declared_path, declares_dependency_in_either_table, normalized};
use super::{interface_origin, malformed, Result};
use crate::registry::Workspace;
use crate::rust_build::MODULE_FILE;
use crate::RestructureError;

/// The rule that declares an interface.
pub(super) const INTERFACE_RULE: &str = "tddy_rust_api";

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

    /// Whether the package's code, and not only its tests, may name `name`.
    pub(crate) fn declares_for_code(&self, name: &str) -> bool {
        self.for_code.contains_key(name)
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
    // `declaring_calls` passes an interface's rule by, which is the one its own build file has.
    let of_an_interface = calls.iter().position(|call| call.rule == INTERFACE_RULE);
    let listing = match of_an_interface {
        Some(index) => vec![(index, attribute)],
        None => declaring_calls(text, attribute),
    };
    let mut found = BTreeMap::new();
    for (index, attribute) in listing {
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

/// The directories of the workspace crates the package at `directory` depends on by path: its library's,
/// and with `for_tests` its tests' too. None for a package with no manifest.
fn path_dependencies(
    workspace: &Workspace<'_>,
    directory: &str,
    for_tests: bool,
) -> Result<Vec<String>> {
    let manifest = read(workspace, &joined(directory, "Cargo.toml"))?.unwrap_or_default();
    Ok(dependencies_of(&manifest)
        .iter()
        .filter(|found| {
            found.table == Table::Dependencies || (for_tests && found.table == Table::Dev)
        })
        .filter_map(|found| declared_path(&found.line))
        .map(|path| normalized(&format!("{directory}/{path}")))
        .collect())
}

/// The label of the interface `name` in the build file of a crate the package at `directory` depends on,
/// near ones first: a crate that passes its interface on (`pub use x_api::api::routing;`) is the one that
/// declares it, and the crates behind it need not. `in_test` counts the package's dev-dependencies.
fn label_passed_on(
    workspace: &Workspace<'_>,
    directory: &str,
    name: &str,
    in_test: bool,
) -> Result<Option<String>> {
    let mut waiting = VecDeque::from(path_dependencies(workspace, directory, in_test)?);
    let mut seen = BTreeSet::new();
    while let Some(next) = waiting.pop_front() {
        if !seen.insert(next.clone()) {
            continue;
        }
        if let Some(label) = ContractCrates::of(workspace, &next)?.label_of(name, false) {
            return Ok(Some(label.clone()));
        }
        waiting.extend(path_dependencies(workspace, &next, false)?);
    }
    Ok(None)
}

/// The crate name of the interface `label` names, `None` when it names something else.
pub(super) fn interface_at(workspace: &Workspace<'_>, label: &str) -> Result<Option<String>> {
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
    /// The groups of other packages' files that the destination's tests compile.
    pub(crate) test_files: BTreeSet<String>,
    /// The directories of the interfaces that go on naming what moved, which list the destination.
    pub(crate) named_by_interfaces: BTreeMap<String, NamedIn>,
}

impl CarriedInterfaces {
    /// Each label the package at `directory` gains, with the attribute it goes in.
    pub(crate) fn for_package(&self, directory: &str) -> Vec<(&'static str, String)> {
        if directory != self.directory {
            return Vec::new();
        }
        let listed = |attribute: &'static str, labels: &BTreeSet<String>| {
            let labels: Vec<String> = labels.iter().cloned().collect();
            labels.into_iter().map(move |label| (attribute, label))
        };
        listed("deps", &self.deps)
            .chain(listed("dev_deps", &self.dev_deps))
            .chain(listed("test_compile_data", &self.test_files))
            .collect()
    }
}

/// What code crossing from `origin` to `destination` may name that only a build file declares.
pub(crate) struct Crossing {
    origin_directory: String,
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
        let mut named_at_the_origin = ContractCrates::of(workspace, &origin.dir)?;
        if origin.is_an_interface() {
            // What leaves an interface may go on naming it.
            let (name, label) = (origin.extern_name.clone(), format!("//{}:api", origin.dir));
            named_at_the_origin.for_code.insert(name, label);
        }
        Ok(Crossing {
            origin_directory: origin.dir.clone(),
            origin_manifest: interface_origin::manifest_of(workspace, origin)?,
            origin: named_at_the_origin,
            destination: ContractCrates::of(workspace, &destination.dir)?,
            carried: CarriedInterfaces {
                directory: destination.dir.clone(),
                ..CarriedInterfaces::default()
            },
        })
    }

    /// The crates of `names` — which only test code names when `in_test` — that a manifest has to
    /// declare. The others are interfaces, and the label of each is carried unless the destination
    /// lists it already.
    ///
    /// # Errors
    ///
    /// Refuses when a manifest or a build file that could declare one cannot be read.
    pub(crate) fn left_to_manifests(
        &mut self,
        workspace: &Workspace<'_>,
        names: BTreeSet<String>,
        in_test: bool,
    ) -> Result<BTreeSet<String>> {
        let mut left = BTreeSet::new();
        for name in names {
            let Some(label) = self.label_at_the_origin(workspace, &name, in_test)? else {
                left.insert(name);
                continue;
            };
            if self.destination.label_of(&name, in_test).is_none() {
                let into = match in_test {
                    true => &mut self.carried.dev_deps,
                    false => &mut self.carried.deps,
                };
                into.insert(label);
            }
        }
        Ok(left)
    }

    /// `named`, a moved test's crates with the directory of each one placed in this workspace, without
    /// the interfaces among them: see [`left_to_manifests`](Self::left_to_manifests).
    ///
    /// # Errors
    ///
    /// Refuses for every reason [`left_to_manifests`](Self::left_to_manifests) does.
    pub(crate) fn without_interfaces(
        &mut self,
        workspace: &Workspace<'_>,
        mut named: BTreeMap<String, Option<Destination>>,
    ) -> Result<BTreeMap<String, Option<Destination>>> {
        let unplaced = named.iter().filter(|(_, home)| home.is_none());
        let unplaced = unplaced.map(|(name, _)| name.clone()).collect();
        let left = self.left_to_manifests(workspace, unplaced, true)?;
        named.retain(|name, home| home.is_some() || left.contains(name));
        Ok(named)
    }

    /// The label of the interface `name`, from the origin's build file or from that of the crate the
    /// origin has it through. `None` for a crate the origin's manifest declares.
    fn label_at_the_origin(
        &self,
        workspace: &Workspace<'_>,
        name: &str,
        in_test: bool,
    ) -> Result<Option<String>> {
        if declares_dependency_in_any_table(&self.origin_manifest, name)
            || read(workspace, MODULE_FILE)?.is_none()
        {
            return Ok(None);
        }
        match self.origin.label_of(name, in_test) {
            Some(label) => Ok(Some(label.clone())),
            None => label_passed_on(workspace, &self.origin_directory, name, in_test),
        }
    }

    /// Whether `name` is a crate the origin declares: in either plain table of its manifest, or as an
    /// interface in its build file.
    pub(crate) fn origin_declares(&self, name: &str) -> bool {
        declares_dependency_in_either_table(&self.origin_manifest, name)
            || self.origin.declares(name)
    }

    /// Carry `labels`, groups of other packages' files the destination's tests are to compile.
    pub(crate) fn carry_test_files(&mut self, labels: BTreeSet<String>) {
        self.carried.test_files.extend(labels);
    }

    /// The labels every [`left_to_manifests`](Self::left_to_manifests) so far, and every
    /// [`carry_test_files`](Self::carry_test_files), adds to the destination.
    pub(crate) fn carried(self) -> CarriedInterfaces {
        self.carried
    }
}

/// The label the crate rule of `text` lists for a target named like the crate `name`.
fn label_listed_for(text: &str, name: &str) -> Option<String> {
    let calls = build_file::calls(text);
    ["deps", "dev_deps"]
        .into_iter()
        .flat_map(|attribute| declaring_calls(text, attribute))
        .flat_map(|(index, attribute)| build_file::labels_of(text, &calls[index], attribute))
        .find(|label| {
            let target = label.rsplit([':', '/']).next().unwrap_or_default();
            target.replace('-', "_") == name
        })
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
    let manifest = interface_origin::declaring_manifest(origin);
    let declared_by_none = match build_file {
        Ok(Some((path, _))) if origin.is_an_interface() => {
            format!("{manifest} gives no line for, whether or not {path} lists it")
        }
        Ok(Some((path, text))) => match label_listed_for(&text, name) {
            Some(label) => format!("{path} lists as `{label}` but {manifest} does not declare"),
            None => format!("neither {manifest} nor {path} declares"),
        },
        Ok(None) => format!("{manifest} does not declare"),
        Err(unreadable) => return unreadable,
    };
    malformed(format!(
        "the moved {moved} names `{name}`, which {declared_by_none} — there is nothing to carry across"
    ))
}
