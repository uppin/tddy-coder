//! What the packages that compile a file may name.

use crate::crate_move::contract_crates::ContractCrates;
use crate::crate_move::manifest_edits::{self, Table};
use crate::crate_move::sharers::packages_sharing;
use crate::crate_move::unlisted::Unlisted;
use crate::registry::Workspace;
use crate::Result;

use super::refusals;

/// The crates one package may name.
#[derive(Debug, Default)]
pub(super) struct Declared {
    /// Its `Cargo.toml`.
    pub(super) manifest: String,
    /// The interfaces its build file lists, which no manifest names.
    pub(super) interfaces: ContractCrates,
    /// The crates its manifest declares and its build file leaves out.
    pub(super) unlisted: Unlisted,
}

/// Another package that compiles the file.
#[derive(Debug)]
pub(super) struct Sharer {
    directory: String,
    only_tests: bool,
    declared: Declared,
}

/// Every package whose crates a path of the file must be among.
#[derive(Debug, Default)]
pub(super) struct Compiling {
    pub(super) own: Declared,
    pub(super) sharers: Vec<Sharer>,
}

impl Compiling {
    /// The packages that compile `file` of the package at `directory`.
    ///
    /// # Errors
    ///
    /// Refuses when one of their manifests, build files or sources cannot be read.
    pub(super) fn of(workspace: &Workspace<'_>, directory: &str, file: &str) -> Result<Self> {
        let sharers = packages_sharing(workspace, directory, file)?
            .into_iter()
            .map(|(directory, only_tests)| {
                Ok(Sharer {
                    declared: Declared::of(workspace, &directory)?,
                    directory,
                    only_tests,
                })
            })
            .collect::<Result<_>>()?;
        Ok(Compiling {
            own: Declared::of(workspace, directory)?,
            sharers,
        })
    }

    /// Why `krate` cannot be named at `line` of `file`, where `written` is, as a sentence.
    pub(super) fn obstacle(
        &self,
        file: &str,
        line: u32,
        written: &str,
        krate: &str,
        in_test: bool,
    ) -> Option<String> {
        if !self.own.declares(krate, in_test) {
            return Some(refusals::undeclared_crate(file, line, written, krate));
        }
        if self.own.leaves_out(krate, in_test) {
            return Some(refusals::unlisted_crate(file, line, written, krate));
        }
        self.sharers
            .iter()
            .find(|sharer| {
                let in_test = in_test || sharer.only_tests;
                !sharer.declared.declares(krate, in_test)
                    || sharer.declared.leaves_out(krate, in_test)
            })
            .map(|sharer| {
                refusals::missing_in_a_sharer(file, line, written, krate, &sharer.directory)
            })
    }
}

impl Declared {
    fn of(workspace: &Workspace<'_>, directory: &str) -> Result<Self> {
        let manifest = workspace.read(&format!("{directory}/Cargo.toml"))?;
        Ok(Declared {
            interfaces: ContractCrates::of(workspace, directory)?,
            unlisted: Unlisted::of(workspace, directory, &manifest)?,
            manifest,
        })
    }

    /// Whether the package declares `krate`.
    ///
    /// A path under `#[cfg(test)]` may be served by either table, since cargo compiles a test against
    /// `[dependencies]` and `[dev-dependencies]` alike; a path anywhere else needs the ordinary table.
    fn declares(&self, krate: &str, in_test: bool) -> bool {
        if in_test {
            manifest_edits::declares_dependency_in_either_table(&self.manifest, krate)
                || self.interfaces.declares(krate)
        } else {
            manifest_edits::declares_dependency(&self.manifest, Table::Dependencies, krate)
                || self.interfaces.declares_for_code(krate)
        }
    }

    /// Whether the build file leaves out `krate`, which the manifest declares.
    fn leaves_out(&self, krate: &str, in_test: bool) -> bool {
        self.unlisted.has(krate, in_test) && !self.interfaces.declares(krate)
    }
}
