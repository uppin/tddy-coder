//! The crates that name the destination once a move has been applied, and which of them name it only in
//! their tests: those depend on it in `[dev-dependencies]` (`dev_deps`), the others in
//! `[dependencies]` (`deps`).

use std::collections::BTreeSet;

use super::bazel_deps::read;
use super::destination::DestinationKind;
use super::source_scan::{masked_code, test_declarations, test_only_spans};
use super::{crate_holding, moving, PlannedRewrite, Result};
use crate::plan::Reexport;
use crate::registry::Workspace;

/// The directories of a package whose files cargo builds with its `[dev-dependencies]`.
const BUILT_WITH_DEV_DEPENDENCIES: [&str; 3] = ["tests/", "benches/", "examples/"];

/// What a file that is compiled for tests alone says of itself.
const A_TEST_FILE: &str = "#![cfg(test)]";

/// Where a dependent names the destination.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum NamedIn {
    Code,
    /// Nowhere else: its library and binaries build without the destination.
    TestsOnly,
}

/// The directories of the crates that will name the destination.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub(crate) struct Dependents {
    in_code: BTreeSet<String>,
    in_tests: BTreeSet<String>,
    /// Those among them that are interfaces, which no manifest speaks for.
    interfaces: BTreeSet<String>,
}

impl Dependents {
    /// Every crate that will name the destination once `moving` has been applied.
    ///
    /// A facade keeps the crate the module left naming it. A re-pointed caller does the same from
    /// whichever crate it sits in, which need not be that one — a workspace-wide move re-points callers
    /// in crates the plan never mentioned, and each of them needs the dependency or stops compiling.
    ///
    /// The destination itself is not one: its library has the module, and its tests and binaries are
    /// given that library undeclared.
    ///
    /// # Errors
    ///
    /// Refuses a caller that is in no crate, and a file that cannot be read.
    pub(crate) fn of(
        workspace: &Workspace<'_>,
        moving: &moving::Move,
        rewrites: &[PlannedRewrite],
    ) -> Result<Self> {
        let mut found = Dependents::default();
        if moving.reexport != Reexport::None {
            found.in_code.insert(moving.origin.dir.clone());
            return found.telling_interfaces(workspace);
        }

        for rewrite in rewrites {
            let directory = crate_holding(workspace, &rewrite.path)?;
            if directory == moving.destination.dir || found.in_code.contains(&directory) {
                continue;
            }
            if is_test_code(workspace, &directory, rewrite)? {
                found.in_tests.insert(directory);
            } else {
                found.in_code.insert(directory);
            }
        }
        // The parent's own `use <module>::*;`, rewritten to name the destination, is a caller too.
        if moving.has_parent_reexport(workspace)? {
            found.in_code.insert(moving.origin.dir.clone());
        }
        found.telling_interfaces(workspace)
    }

    fn telling_interfaces(mut self, workspace: &Workspace<'_>) -> Result<Self> {
        for directory in self.in_code.iter().chain(&self.in_tests) {
            if DestinationKind::at(workspace, directory)? == DestinationKind::Interface {
                self.interfaces.insert(directory.clone());
            }
        }
        Ok(self)
    }

    pub(crate) fn contains(&self, directory: &str) -> bool {
        self.in_code.contains(directory) || self.in_tests.contains(directory)
    }

    pub(crate) fn absorb(&mut self, other: Dependents) {
        self.in_code.extend(other.in_code);
        self.in_tests.extend(other.in_tests);
        self.interfaces.extend(other.interfaces);
    }

    /// Each crate once, with where it names the destination.
    pub(crate) fn each(&self) -> impl Iterator<Item = (&String, NamedIn)> {
        let only_in_tests = self.in_tests.difference(&self.in_code);
        self.in_code
            .iter()
            .map(|directory| (directory, NamedIn::Code))
            .chain(only_in_tests.map(|directory| (directory, NamedIn::TestsOnly)))
    }

    /// Those of [`each`](Self::each) that have a manifest.
    pub(crate) fn with_a_manifest(&self) -> impl Iterator<Item = (&String, NamedIn)> {
        self.each()
            .filter(|(directory, _)| !self.is_an_interface(directory))
    }

    /// Those of [`each`](Self::each) that are interfaces.
    pub(crate) fn that_are_interfaces(&self) -> impl Iterator<Item = (&String, NamedIn)> {
        self.each()
            .filter(|(directory, _)| self.is_an_interface(directory))
    }

    pub(crate) fn is_an_interface(&self, directory: &str) -> bool {
        self.interfaces.contains(directory)
    }
}

/// Whether `rewrite`, in the crate at `directory`, is in code only the crate's tests are built from.
fn is_test_code(
    workspace: &Workspace<'_>,
    directory: &str,
    rewrite: &PlannedRewrite,
) -> Result<bool> {
    let below = rewrite
        .path
        .strip_prefix(directory)
        .map(|below| below.trim_start_matches('/'))
        .unwrap_or(&rewrite.path);
    let kind = DestinationKind::at(workspace, directory)?;
    let is_a_crate = kind == DestinationKind::Crate;
    if is_a_crate
        && BUILT_WITH_DEV_DEPENDENCIES
            .iter()
            .any(|tests| below.starts_with(tests))
    {
        return Ok(true);
    }
    let text = workspace.read(&rewrite.path)?;
    let in_a_test_item = test_only_spans(&text)
        .iter()
        .any(|span| span.contains(&rewrite.span.start));
    if in_a_test_item || is_a_test_file(&text) {
        return Ok(true);
    }
    let modules_dir = kind.modules_dir(directory);
    let roots: &[&str] = match kind {
        DestinationKind::Crate => &["lib.rs", "main.rs"],
        DestinationKind::Interface => &["mod.rs"],
    };
    match rewrite.path.strip_prefix(&format!("{modules_dir}/")) {
        Some(source) => is_declared_for_tests(workspace, &modules_dir, roots, source),
        None => Ok(false),
    }
}

fn is_a_test_file(text: &str) -> bool {
    masked_code(text)
        .lines()
        .any(|line| line.trim_end() == A_TEST_FILE)
}

/// Whether the library's file `source` (`outer/inner_tests.rs`) below `modules_dir`, whose crate root is
/// one of `roots`, or a module above it, is declared `#[cfg(test)] mod …;`. One placed by `#[path]` or
/// declared in an inline module is not looked for, and reads as ordinary code.
fn is_declared_for_tests(
    workspace: &Workspace<'_>,
    modules_dir: &str,
    roots: &[&str],
    source: &str,
) -> Result<bool> {
    let mut modules: Vec<&str> = source.trim_end_matches(".rs").split('/').collect();
    if modules.last() == Some(&"mod") {
        modules.pop();
    }
    for (depth, module) in modules.iter().enumerate() {
        let declaring = match modules[..depth].join("/") {
            root if root.is_empty() => roots.iter().map(|root| root.to_string()).collect(),
            above => vec![format!("{above}.rs"), format!("{above}/mod.rs")],
        };
        for file in declaring {
            let text = read(workspace, &format!("{modules_dir}/{file}"))?.unwrap_or_default();
            if test_declarations(&text)
                .iter()
                .any(|declaration| declaration.name == *module)
            {
                return Ok(true);
            }
        }
    }
    Ok(false)
}
