use crate::crate_move::bazel_deps::read;
use crate::crate_move::contract_crates::interface_at;
use crate::crate_move::interface_origin::{declaring_manifest, manifest_of};
use crate::crate_move::manifest_edits;
use crate::RestructureError;

use super::Result;

use std::path::Path;

use crate::registry::Workspace;

/// What a destination is, which decides where its modules sit and what declares its dependencies.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DestinationKind {
    /// A crate with a manifest, its modules under `src/`.
    Crate,
    /// The interface of a crate: an `api/` only a build file describes, its modules beside its
    /// `mod.rs` and reached through `api`.
    Interface,
}

impl DestinationKind {
    /// What the directory `dir`, which holds a manifest or an interface, is.
    pub(crate) fn at(workspace: &Workspace<'_>, dir: &str) -> Result<DestinationKind> {
        if read(workspace, &format!("{dir}/Cargo.toml"))?.is_some() {
            return Ok(DestinationKind::Crate);
        }
        Ok(match interface_at(workspace, &format!("//{dir}:api"))? {
            Some(_) => DestinationKind::Interface,
            None => DestinationKind::Crate,
        })
    }

    /// The directory the modules of the crate at `dir` sit in.
    pub(crate) fn modules_dir(self, dir: &str) -> String {
        match self {
            DestinationKind::Crate => format!("{dir}/src"),
            DestinationKind::Interface => dir.to_string(),
        }
    }

    /// The file that declares them.
    pub(crate) fn declares_modules_in(self, dir: &str) -> String {
        match self {
            DestinationKind::Crate => format!("{dir}/src/lib.rs"),
            DestinationKind::Interface => format!("{dir}/mod.rs"),
        }
    }

    /// Their path inside the crate, before a module's own: an interface's are in `api`.
    pub(crate) fn modules_path(self) -> Vec<String> {
        match self {
            DestinationKind::Crate => Vec::new(),
            DestinationKind::Interface => vec!["api".to_string()],
        }
    }
}

/// Where a module is going, resolved from the plan's `to` and the destination's own manifest.
///
/// The crate *name* is never taken from the directory name: `packages/tddy-daemon-kernel` could
/// declare any `[package] name`, and a caller's `use` path needs the declared one with its hyphens
/// turned into underscores. Reading the manifest is the only correct source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Destination {
    /// The destination crate's directory, relative to the repository root, as the plan gave it.
    pub dir: String,
    /// `[package] name` from the destination's `Cargo.toml` — e.g. `tddy-daemon-kernel`.
    pub package: String,
    /// The identifier a `use` path needs — `package` with `-` replaced by `_`.
    pub extern_name: String,
    pub kind: DestinationKind,
}

impl Destination {
    /// Read a destination from its `Cargo.toml`.
    ///
    /// Refuses a directory with no manifest rather than creating one: a plan that names a crate
    /// which does not exist is a plan defect, unless its line carries `name`, which is what
    /// creates a crate (see [`NewCrate`](crate::NewCrate)).
    pub fn read_on(fs: &dyn tddy_fs_contract::Fs, root: &Path, dir: &str) -> Result<Destination> {
        let manifest = root.join(dir).join("Cargo.toml");
        let text = fs.read_to_string(&manifest);
        Destination::from_manifest(dir, &manifest.display().to_string(), text)
    }

    /// [`Destination::read_on`] through `workspace`'s overlay rather than from disk, so an operation
    /// reads the crate an earlier operation of the same plan created the way `apply` reads it. A
    /// directory with no manifest whose build file declares an interface is that interface.
    ///
    /// # Errors
    ///
    /// Refuses as [`Destination::read_on`] does; a missing manifest's refusal says that `name` creates
    /// the crate.
    pub fn read_in(workspace: &Workspace<'_>, dir: &str) -> Result<Destination> {
        let manifest = format!("{dir}/Cargo.toml");
        if read(workspace, &manifest)?.is_none() {
            let dir = dir.trim_end_matches('/');
            if let Some(name) = interface_at(workspace, &format!("//{dir}:api"))? {
                return Ok(Destination {
                    dir: dir.to_string(),
                    package: name.clone(),
                    extern_name: name,
                    kind: DestinationKind::Interface,
                });
            }
        }
        let text = workspace.read(&manifest);
        Destination::from_manifest(dir, &manifest, text)
    }

    /// The destination `dir`'s manifest declares, where reading it gave `text`.
    fn from_manifest<E: std::fmt::Display>(
        dir: &str,
        manifest: &str,
        text: std::result::Result<String, E>,
    ) -> Result<Destination> {
        let text = text.map_err(|error| {
            RestructureError::MalformedPlan(format!(
                "`{dir}` is not a crate: {manifest} could not be read ({error}) — add `name` to \
                 create it"
            ))
        })?;
        let package = declared_package_name(&text).ok_or_else(|| {
            RestructureError::MalformedPlan(format!("{manifest} declares no `[package] name`"))
        })?;

        Ok(Destination {
            dir: dir.to_string(),
            package: package.to_string(),
            extern_name: package.replace('-', "_"),
            kind: DestinationKind::Crate,
        })
    }

    pub(crate) fn is_an_interface(&self) -> bool {
        self.kind == DestinationKind::Interface
    }

    /// The directory its modules sit in.
    pub(crate) fn modules_dir(&self) -> String {
        self.kind.modules_dir(&self.dir)
    }

    /// The file that declares its modules.
    pub(crate) fn declares_modules_in(&self) -> String {
        self.kind.declares_modules_in(&self.dir)
    }

    /// The file `a/b.rs` of its module `path` (`["a", "b"]`, or `["api", "a", "b"]` in an interface).
    pub(crate) fn module_file(&self, path: &[String]) -> String {
        let below = path
            .get(self.kind.modules_path().len()..)
            .unwrap_or_default();
        format!("{}/{}.rs", self.modules_dir(), below.join("/"))
    }

    /// The path another crate writes before one of its modules.
    pub(crate) fn outside_path(&self) -> String {
        match self.kind {
            DestinationKind::Crate => self.extern_name.clone(),
            DestinationKind::Interface => format!("{}::api", self.extern_name),
        }
    }

    /// The path its own code writes before one of its modules.
    pub(crate) fn inside_path(&self) -> &'static str {
        match self.kind {
            DestinationKind::Crate => "crate",
            DestinationKind::Interface => "crate::api",
        }
    }

    /// The path `file` writes before one of its modules: the inside one in its own library, the
    /// outside one everywhere else.
    ///
    /// An integration test, example or bench is a crate of its own, and so is the `src/main.rs` or
    /// `src/bin/` beside a library. Default target paths are assumed, and a module under `src/` is
    /// taken to be the library's: no `[lib] path`, `[[bin]] path` or binary's `mod` line is read.
    pub(crate) fn path_written_in(&self, file: &str) -> String {
        if self.library_holds(file) {
            self.inside_path().to_string()
        } else {
            self.outside_path()
        }
    }

    /// Whether `file` is part of this crate's own library, by the default target paths
    /// [`Self::path_written_in`] names.
    pub(crate) fn library_holds(&self, file: &str) -> bool {
        Path::new(file)
            .strip_prefix(self.modules_dir())
            .is_ok_and(|below| {
                self.is_an_interface()
                    || !(below == Path::new("main.rs") || below.starts_with("bin"))
            })
    }

    /// The crate this one reaches under `extern_name` by a **path** dependency, if it declares one.
    ///
    /// This is what lets a chain of re-exports be followed: resolving one hop yields a crate name,
    /// and reading the next hop needs that crate's own directory. Both dependency tables are read,
    /// because a facade a test reaches through may be declared in either.
    ///
    /// `None` when the dependency is not declared, or is declared without a path — a registry
    /// crate's sources are not in this workspace to read a further re-export out of, and its
    /// dependency line has to be carried across verbatim rather than authored.
    pub(crate) fn path_dependency(
        &self,
        workspace: &Workspace<'_>,
        extern_name: &str,
    ) -> Result<Option<Destination>> {
        let text = manifest_of(workspace, self).map_err(|error| {
            RestructureError::MalformedPlan(format!(
                "{} could not be read ({error})",
                declaring_manifest(self)
            ))
        })?;

        let declared = manifest_edits::dependency_line_from_either_table(&text, extern_name);
        let Some(relative) = declared.as_deref().and_then(manifest_edits::declared_path) else {
            return Ok(None);
        };

        let dir = manifest_edits::normalized(&format!("{}/{relative}", self.dir));
        Destination::read_in(workspace, &dir).map(Some)
    }
}

/// The `[package] name` a manifest declares, read without a TOML parser.
///
/// One key of one table is all this needs, and the shape it has to survive is a workspace manifest
/// where `[dependencies]` and `[[bin]]` also carry a `name`. Scoping the search to the lines between
/// `[package]` and the next table header is what keeps those out; a dependency's name being returned
/// as the crate's would produce a `use` path that compiles nowhere.
pub(crate) fn declared_package_name(manifest: &str) -> Option<&str> {
    manifest
        .lines()
        .map(str::trim)
        .skip_while(|line| *line != "[package]")
        .skip(1)
        .take_while(|line| !line.starts_with('['))
        .filter_map(|line| line.split_once('='))
        .find(|(key, _)| key.trim() == "name")
        .and_then(|(_, value)| quoted(value))
}

/// The contents of the first double-quoted string in `value`, or `None` if it is not one.
fn quoted(value: &str) -> Option<&str> {
    let opened = value.trim_start().strip_prefix('"')?;
    opened.find('"').map(|end| &opened[..end])
}
