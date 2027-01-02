//! Following a path through the origin's re-exports to the place it is defined.
//!
//! [`module_home::defining_crate`] resolves **one** hop, at the origin's crate root, and answers
//! which crate a module belongs to. A moved file's paths need more than that: `super::helper` from a
//! nested module reaches a name the parent module only *globs in* from another crate, and
//! `crate::roster` reaches a module the origin fills with nothing but a glob. Both have to be
//! followed to the item and the crate that define it, because that is what the path has to be
//! re-pointed at.
//!
//! The walk reads sources and nothing else: a `mod` block or file, the `use` items at a module's top
//! level, the items it defines. A name is looked for in the order Rust resolves it — a child module,
//! an item defined in the module, an explicit `use`, then the module's globs, each of which has to
//! *confirm* the name before it counts. A crate this workspace does not reach by a path dependency
//! cannot confirm one, so a glob from it is not followed; an explicit `use` of it is, because the
//! source says so outright.

use std::collections::BTreeSet;

use super::destination::Destination;
use super::header::written_prefix;
use super::source_scan::{items_of_module, ChildModule, ModuleItems};
use super::survey::resolved_against;
use super::{malformed, Result};
use crate::registry::Workspace;
use crate::RestructureError;

/// The crate-rooted path `path` is defined at, once every re-export on the way is followed.
///
/// `origin::outer::helper` is returned as `destination::helper_mod::helper` when `outer` globs
/// `destination::helper_mod`. A path the origin defines itself, and one this walk cannot see
/// further into, come back as written. A path that does not begin with the origin's extern name is
/// left alone: its meaning does not change when a file leaves the origin.
///
/// # Errors
///
/// Refuses when the origin's crate root cannot be read, a module file the path goes through exists
/// and cannot be read, or a `super::` in a source climbs above the crate root.
pub(crate) fn followed(
    workspace: &Workspace<'_>,
    origin: &Destination,
    path: &str,
) -> Result<String> {
    let segments: Vec<String> = path.split("::").map(str::to_string).collect();
    if segments.first() != Some(&origin.extern_name) {
        return Ok(path.to_string());
    }

    let mut walk = Walk {
        workspace,
        visited: BTreeSet::new(),
        as_other_crates_write_it: false,
        searching_globs: false,
    };
    Ok(walk
        .follow_absolute(origin, &segments)?
        .unwrap_or_else(|| path.to_string()))
}

/// What a file of `origin` writes for `path` to name the crate that defines the item: every re-export
/// that leads from one crate to another is followed, those of the crates `origin` depends on included.
///
/// A re-export inside the defining crate is not followed: `kernel::Settings` stays that where `kernel`
/// holds `mod hidden; pub use hidden::Settings;`, because no other crate can write the longer path. A path
/// this walk cannot see further into comes back as written.
///
/// # Errors
///
/// Refuses for every reason [`followed`] does.
pub(crate) fn as_its_crate_offers_it(
    workspace: &Workspace<'_>,
    origin: &Destination,
    path: &str,
) -> Result<String> {
    let segments: Vec<String> = path.split("::").map(str::to_string).collect();
    let mut walk = Walk {
        workspace,
        visited: BTreeSet::new(),
        as_other_crates_write_it: true,
        searching_globs: false,
    };
    Ok(walk
        .follow_absolute(origin, &segments)?
        .unwrap_or_else(|| path.to_string()))
}

/// What `path`, which `origin` passes on from the crate `defining`, is called there, with how many bytes
/// of `path` that replaces. A walk that ends in another crate says nothing of the modules on the way, and
/// the origin's name alone is replaced.
///
/// # Errors
///
/// Refuses for every reason [`followed`] does.
pub(crate) fn passed_on(
    workspace: &Workspace<'_>,
    origin: &Destination,
    path: &str,
    defining: &str,
) -> Result<(usize, String)> {
    let written = written_prefix(path);
    let reached = followed(workspace, origin, written)?;
    Ok(match reached.split("::").next() == Some(defining) {
        true => (written.len(), reached),
        false => (origin.extern_name.len(), defining.to_string()),
    })
}

/// A module's text, and where the files of its own child modules live.
struct ModuleSource {
    text: String,
    /// The directory a `mod name;` inside it is looked for in, relative to the repository root.
    dir: String,
    /// The module path inside its crate, outermost first.
    path: Vec<String>,
}

struct Walk<'a, 'w> {
    workspace: &'a Workspace<'w>,
    /// Every absolute path already followed, so a pair of modules re-exporting each other ends.
    visited: BTreeSet<String>,
    /// Whether an item found in a crate the walk entered is given by the path it was entered with, rather
    /// than by the module that defines it, which may be private there.
    as_other_crates_write_it: bool,
    /// Whether the walk is asking which of a module's globs brings a name in.
    searching_globs: bool,
}

impl Walk<'_, '_> {
    /// Follow a crate-rooted path whose first segment is a crate: `krate`'s own, or one `krate`
    /// reaches by a path dependency.
    ///
    /// `None` when the path cannot be confirmed: its crate is not readable here, or no module on the
    /// way holds the name.
    fn follow_absolute(&mut self, krate: &Destination, full: &[String]) -> Result<Option<String>> {
        let Some((head, rest)) = full.split_first() else {
            return Ok(None);
        };
        if !self.visited.insert(full.join("::")) {
            return Ok(None);
        }

        let target = if *head == krate.extern_name {
            krate.clone()
        } else {
            match krate.path_dependency(self.workspace, head)? {
                Some(dependency) => dependency,
                None => return Ok(None),
            }
        };
        // An interface's root only places its `api`, which is where its modules are.
        let path = target.kind.modules_path();
        let Some(rest) = rest.strip_prefix(path.as_slice()) else {
            return Ok(None);
        };
        let root = ModuleSource {
            text: self.workspace.read(&target.declares_modules_in())?,
            dir: target.modules_dir(),
            path,
        };
        let found = self.walk(&target, &root, rest)?;
        let entered = self.as_other_crates_write_it && *head != krate.extern_name;
        Ok(found.map(
            |path| match path.split("::").next() == Some(head.as_str()) {
                true if entered => full.join("::"),
                _ => path,
            },
        ))
    }

    fn walk(
        &mut self,
        krate: &Destination,
        module: &ModuleSource,
        rest: &[String],
    ) -> Result<Option<String>> {
        let items = items_of_module(&module.text);
        let Some((name, tail)) = rest.split_first() else {
            return self.address_of(krate, module, &items);
        };

        if let Some(child) = items.children.iter().find(|child| child.name == *name) {
            return match self.child_source(module, child)? {
                Some(source) => self.walk(krate, &source, tail),
                None => Ok(None),
            };
        }
        if items.defined.contains(name) {
            return Ok(Some(address(krate, &module.path, rest)));
        }

        for leaf in items.uses.iter().filter(|leaf| !leaf.glob) {
            if leaf.bound_name() != Some(name.as_str()) {
                continue;
            }
            let mut target = self.absolute(krate, module, &items, &leaf.segments)?;
            target.extend(tail.iter().cloned());
            // The leaf brings in a module. Whether the rest is in there decides which glob a name came
            // through, so a search through globs is not told of a path nobody has seen.
            if self.searching_globs && !tail.is_empty() {
                return self.follow_absolute(krate, &target);
            }
            return Ok(Some(self.followed_or_as_written(krate, target)?));
        }

        for leaf in items.uses.iter().filter(|leaf| leaf.glob) {
            let mut candidate = self.absolute(krate, module, &items, &leaf.segments)?;
            candidate.extend(rest.iter().cloned());
            let outer = std::mem::replace(&mut self.searching_globs, true);
            let found = self.follow_absolute(krate, &candidate);
            self.searching_globs = outer;
            if let Some(found) = found? {
                return Ok(Some(found));
            }
        }
        Ok(None)
    }

    /// The path of the module itself.
    ///
    /// A module that is nothing but one glob re-export *is* what it globs, so it is followed there:
    /// `pub mod roster { pub use destination::records::*; }` is `destination::records`. A module that
    /// holds anything else of its own is the crate's, and stays where it is.
    fn address_of(
        &mut self,
        krate: &Destination,
        module: &ModuleSource,
        items: &ModuleItems,
    ) -> Result<Option<String>> {
        let nothing_else = items.children.is_empty() && items.defined.is_empty();
        if let ([only], true) = (items.uses.as_slice(), nothing_else) {
            if only.glob {
                let target = self.absolute(krate, module, items, &only.segments)?;
                return Ok(Some(self.followed_or_as_written(krate, target)?));
            }
        }
        Ok(Some(address(krate, &module.path, &[])))
    }

    /// `target` followed to where it is defined, or as written when the walk cannot see further.
    fn followed_or_as_written(
        &mut self,
        krate: &Destination,
        target: Vec<String>,
    ) -> Result<String> {
        let followed = self.follow_absolute(krate, &target)?;
        Ok(followed.unwrap_or_else(|| target.join("::")))
    }

    /// A `use` path from inside `module`, written from the crate root by extern name.
    ///
    /// `crate`, `self` and `super` are resolved against the module's own path; a first segment that
    /// names a module in scope, a child or one another `use` brings in, is that module, which is what
    /// Rust 2018 reads it as; anything else already names a crate.
    fn absolute(
        &self,
        krate: &Destination,
        module: &ModuleSource,
        items: &ModuleItems,
        segments: &[String],
    ) -> Result<Vec<String>> {
        let Some(head) = segments.first() else {
            return Ok(Vec::new());
        };
        let written = segments.join("::");
        let resolved = if matches!(head.as_str(), "crate" | "self" | "super") {
            resolved_against(&written, &krate.extern_name, &module.path)?
        } else if names_a_module_in_scope(items, head) {
            resolved_against(
                &format!("self::{written}"),
                &krate.extern_name,
                &module.path,
            )?
        } else {
            written
        };
        Ok(resolved.split("::").map(str::to_string).collect())
    }

    /// A child module's own source, or `None` when no file for it exists.
    ///
    /// Only a file that is not there means "no such module here"; a file that is there and cannot be
    /// read is an error, since answering `None` would let the move go on with a path it never saw.
    fn child_source(
        &self,
        parent: &ModuleSource,
        child: &ChildModule,
    ) -> Result<Option<ModuleSource>> {
        let dir = format!("{}/{}", parent.dir, child.name);
        let path = parent
            .path
            .iter()
            .cloned()
            .chain(std::iter::once(child.name.clone()))
            .collect();

        let text = match &child.body {
            Some(body) => parent.text[body.clone()].to_string(),
            None => {
                let beside = format!("{}/{}.rs", parent.dir, child.name);
                let inside = format!("{dir}/mod.rs");
                match self.read_if_present(&beside)? {
                    Some(text) => text,
                    None => match self.read_if_present(&inside)? {
                        Some(text) => text,
                        None => return Ok(None),
                    },
                }
            }
        };
        Ok(Some(ModuleSource { text, dir, path }))
    }

    /// The file at `relative`, `None` when there is none, an error naming it when it cannot be read.
    fn read_if_present(&self, relative: &str) -> Result<Option<String>> {
        match self.workspace.read(relative) {
            Ok(text) => Ok(Some(text)),
            Err(RestructureError::Io(error)) if error.kind() == std::io::ErrorKind::NotFound => {
                Ok(None)
            }
            Err(RestructureError::Io(error)) => Err(malformed(format!(
                "`{relative}` cannot be read ({error}), so the paths it declares cannot be followed"
            ))),
            Err(other) => Err(other),
        }
    }
}

/// Whether `head`, the first segment of a `use` path beside `items`, is a name of that module rather than
/// a crate. A `use` of the crate `head` itself (`use async_trait::async_trait;`) does not make it one.
fn names_a_module_in_scope(items: &ModuleItems, head: &str) -> bool {
    items.children.iter().any(|child| child.name == head)
        || items.uses.iter().any(|leaf| {
            !leaf.glob
                && leaf.bound_name() == Some(head)
                && leaf.segments.first().is_some_and(|first| first != head)
        })
}

/// `krate::module::rest`, by the crate's extern name.
fn address(krate: &Destination, module: &[String], rest: &[String]) -> String {
    std::iter::once(krate.extern_name.as_str())
        .chain(module.iter().map(String::as_str))
        .chain(rest.iter().map(String::as_str))
        .collect::<Vec<_>>()
        .join("::")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::overlay::Overlay;

    /// A workspace of crates on disk, each with a manifest and the files a test writes.
    struct AWorkspaceOnDisk {
        directory: tempfile::TempDir,
    }

    fn a_workspace_of_origin_over_destination(
        origin_lib: &str,
        destination_lib: &str,
    ) -> AWorkspaceOnDisk {
        let workspace = AWorkspaceOnDisk {
            directory: tempfile::tempdir().expect("a temporary directory"),
        };
        workspace
            .writing(
                "origin/Cargo.toml",
                "[package]\nname = \"origin\"\n\n[dependencies]\ndestination = { path = \"../destination\" }\n",
            )
            .writing("origin/src/lib.rs", origin_lib)
            .writing("destination/Cargo.toml", "[package]\nname = \"destination\"\n")
            .writing("destination/src/lib.rs", destination_lib)
    }

    impl AWorkspaceOnDisk {
        fn writing(self, relative: &str, text: &str) -> Self {
            let absolute = self.directory.path().join(relative);
            std::fs::create_dir_all(absolute.parent().expect("a parent directory"))
                .expect("the directory is created");
            std::fs::write(absolute, text).expect("the file is written");
            self
        }

        /// Where `path` is defined once the origin's re-exports are followed.
        fn defining(&self, path: &str) -> String {
            self.following(path).expect("the sources read")
        }

        /// Why following `path` was refused.
        fn refusal_following(&self, path: &str) -> String {
            self.following(path)
                .expect_err("the walk was expected to refuse")
                .to_string()
        }

        fn following(&self, path: &str) -> Result<String> {
            let overlay = Overlay::new();
            let workspace = Workspace {
                root: self.directory.path(),
                overlay: &overlay,
                fs: &tddy_fs_testing::DiskFs,
            };
            let origin =
                Destination::read_on(&tddy_fs_testing::DiskFs, self.directory.path(), "origin")
                    .expect("the origin has a manifest");

            followed(&workspace, &origin, path)
        }
    }

    #[test]
    fn an_item_passed_on_from_a_re_exported_module_is_followed_through_that_module() {
        // Given an origin passing on an item of a module it re-exports from the destination
        let workspace = a_workspace_of_origin_over_destination(
            "pub use destination::{config, other};\npub use config::Settings;\n",
            "pub mod config {\n    pub struct Settings;\n}\npub mod other {}\n",
        );

        // Then the item is found in the destination's module
        assert_eq!(
            workspace.defining("origin::Settings"),
            "destination::config::Settings"
        );
    }

    #[test]
    fn an_explicit_re_export_is_followed_into_the_crate_that_defines_the_item() {
        // Given an origin forwarding a module of the destination
        let workspace = a_workspace_of_origin_over_destination(
            "pub use destination::config;\n",
            "pub mod config {\n    pub struct Settings;\n}\n",
        );

        // When a path through the forwarded module is followed
        let defined_at = workspace.defining("origin::config::Settings");

        // Then it is the destination's item
        assert_eq!(defined_at, "destination::config::Settings");
    }

    #[test]
    fn a_glob_re_export_counts_only_for_a_name_the_target_defines() {
        // Given a module globbing the destination, which defines one of the two names asked for
        let workspace = a_workspace_of_origin_over_destination(
            "pub mod outer {\n    pub use destination::helpers::*;\n}\n",
            "pub mod helpers {\n    pub fn present() {}\n}\n",
        );

        // When both are followed
        let present = workspace.defining("origin::outer::present");
        let absent = workspace.defining("origin::outer::absent");

        // Then the defined one moves to the destination and the other stays where it was written
        assert_eq!(present, "destination::helpers::present");
        assert_eq!(absent, "origin::outer::absent");
    }

    #[test]
    fn an_item_the_origin_defines_beside_a_glob_stays_the_origins() {
        // Given a module that defines `helper` itself and also globs a module defining it
        let workspace = a_workspace_of_origin_over_destination(
            "pub mod outer {\n    pub use destination::helpers::*;\n    pub fn helper() {}\n}\n",
            "pub mod helpers {\n    pub fn helper() {}\n}\n",
        );

        // When it is followed
        let defined_at = workspace.defining("origin::outer::helper");

        // Then the explicit definition wins over the glob
        assert_eq!(defined_at, "origin::outer::helper");
    }

    #[test]
    fn a_module_that_is_one_glob_re_export_is_the_module_it_globs() {
        // Given a module holding nothing but a glob of a destination module
        let workspace = a_workspace_of_origin_over_destination(
            "pub mod roster {\n    pub use destination::records::*;\n}\n",
            "pub mod records {\n    pub fn id() {}\n}\n",
        );

        // When the module itself is followed
        let defined_at = workspace.defining("origin::roster");

        // Then it is the destination's module
        assert_eq!(defined_at, "destination::records");
    }

    #[test]
    fn two_modules_re_exporting_each_other_end_the_walk_where_it_began() {
        // Given globs that point at each other, each crate depending on the other, defining nothing
        let workspace =
            a_workspace_of_origin_over_destination("pub use destination::*;\n", "pub use origin::*;\n")
                .writing(
                    "destination/Cargo.toml",
                    "[package]\nname = \"destination\"\n\n[dependencies]\norigin = { path = \"../origin\" }\n",
                );

        // When a name neither defines is followed
        let defined_at = workspace.defining("origin::missing");

        // Then the path is returned as written
        assert_eq!(defined_at, "origin::missing");
    }

    #[test]
    fn a_module_file_that_cannot_be_read_refuses_the_walk_instead_of_ending_it() {
        // Given a module declared as a file, where a directory stands in the file's place
        let workspace = a_workspace_of_origin_over_destination("pub mod broken;\n", "")
            .writing("origin/src/broken.rs/placeholder", "");

        // When a path through the module is followed
        let refusal = workspace.refusal_following("origin::broken::item");

        // Then the walk refuses, naming the file
        assert!(
            refusal.contains("origin/src/broken.rs"),
            "the refusal did not name the unreadable file: {refusal}"
        );
    }

    #[test]
    fn a_module_with_no_file_ends_the_walk_where_it_was_written() {
        // Given a module declared with no file behind it
        let workspace = a_workspace_of_origin_over_destination("pub mod absent;\n", "");

        // When a path through it is followed
        let defined_at = workspace.defining("origin::absent::item");

        // Then the path is returned as written
        assert_eq!(defined_at, "origin::absent::item");
    }

    #[test]
    fn a_path_naming_another_crate_is_left_alone() {
        // Given any origin
        let workspace = a_workspace_of_origin_over_destination("", "");

        // When a path rooted in another crate is followed
        let defined_at = workspace.defining("destination::config::Settings");

        // Then it is returned as written
        assert_eq!(defined_at, "destination::config::Settings");
    }
}
