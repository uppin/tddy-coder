//! The path survey: every path a moved file names, and the crate that defines what each reaches.
//!
//! A cross-crate move used to decide what the moved file depends on, and how its paths must be
//! rewritten, from its header `use` lines read as strings. Four defects followed from that — a
//! facade followed back into the destination, the destination named by its own extern name, a
//! crate named only in a body carried nowhere, a `super::` import read as an edge back — and all of
//! them are the same gap: the move never looked at every path, and never resolved the ones it did.
//!
//! The survey reads `use` items at any depth **and** paths in bodies, resolves `self::` and
//! `super::` against the file's own module path before anything else, and follows each through the
//! origin's re-exports (glob and chained) to the crate that **defines** the item. The header
//! rewrite, the edge test and the manifest pass all read it, so they cannot disagree about what the
//! file names. `check-parity` reads it too, for the findings `check --deep` owes.

use std::collections::BTreeSet;

use super::contract_crates::ContractCrates;
use super::destination::Destination;
use super::manifest_edits;
use super::source_scan::{items_of_module, sightings, Sighting};
use super::test_binary::{is_a_built_in_root, names_bound_in};
use super::{interface_origin, malformed, reexports, Result};
use crate::crate_move::manifest_edits::target_tables;
use crate::edit::Position;
use crate::registry::Workspace;

/// One path the moved file writes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SurveyedPath {
    /// The path as written: `super::helper`, `crate::config::DaemonConfig`, `shared::Clock`.
    pub(crate) written: String,
    /// The path with `self`/`super`/`crate` resolved against the moved file's module path,
    /// crate-rooted by extern name: `origin::outer::helper`.
    pub(crate) resolved: String,
    /// The extern name of the crate that defines the item, after following re-exports.
    pub(crate) defining_crate: String,
    /// The crate-rooted path of the item where it is defined, after following re-exports:
    /// `destination::helper_mod::helper` for the `resolved` path above when `outer` globs it in.
    /// Equal to `resolved` when the path is not the origin's to forward.
    pub(crate) defined_at: String,
    /// Whether the path is written under a `#[cfg(test)]` item — what sends a crate to
    /// `[dev-dependencies]`.
    pub(crate) in_test: bool,
    /// Whether the path is in a body rather than a `use` item.
    pub(crate) in_body: bool,
    /// Where it is written, one-based. Every leaf of one `use` tree shares the tree's.
    pub(crate) site: Position,
    /// Whether it is the path of a `pub(in …)` restriction: a visibility the header pass respells,
    /// never an edge back and never a crate for the manifest.
    pub(crate) restriction: bool,
}

/// Every path a moved file names, in the order it names them.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct PathSurvey {
    pub(crate) paths: Vec<SurveyedPath>,
}

/// Survey `text`, the moved file, which sits at `module_path` (`["outer", "inner"]`) inside
/// `origin`.
///
/// A path is surveyed when it is relative to the file's own crate (`crate`, `self`, `super`) or
/// names a crate. A `use` item's first segment is a crate unless the file binds the name itself; in
/// code a path is only read as one when the origin's manifest or build file declares its first segment, because
/// `PermissionMode::Plan` and `mpsc::channel` are paths too, and a dependency line for either would
/// be a manifest edit nobody asked for.
///
/// # Errors
///
/// Refuses when a path climbs above the crate root, or a file the walk through the origin's
/// re-exports must read cannot be.
pub(crate) fn survey_moved_file(
    workspace: &Workspace<'_>,
    text: &str,
    origin: &Destination,
    module_path: &[String],
) -> Result<PathSurvey> {
    surveyed(workspace, text, origin, Some(module_path))
}

/// Survey `text`, a file of `origin`'s package that is outside its library: an integration test, an
/// example, a bench or a binary.
///
/// Such a file is a crate of its own, or part of one. Its `crate::`, `self::` and `super::` paths are that
/// crate's and are not surveyed, and it names the library by `origin`'s extern name.
///
/// # Errors
///
/// Refuses for every reason [`survey_moved_file`] does.
pub(crate) fn survey_file_beside_the_library(
    workspace: &Workspace<'_>,
    text: &str,
    origin: &Destination,
) -> Result<PathSurvey> {
    surveyed(workspace, text, origin, None)
}

/// The survey of a file at `module_path` of `origin`'s library, or outside it when there is none.
fn surveyed(
    workspace: &Workspace<'_>,
    text: &str,
    origin: &Destination,
    module_path: Option<&[String]>,
) -> Result<PathSurvey> {
    let manifest = interface_origin::manifest_of(workspace, origin)?;
    let without_a_line = interface_origin::listed_without_a_line(workspace, origin)?;
    let interfaces = ContractCrates::of(workspace, &origin.dir)?;
    let is_declared = |name: &str| {
        target_tables::declares_dependency_in_any_table(&manifest, name)
            || interfaces.declares(name)
            || without_a_line.contains(name)
            || (module_path.is_none() && name == origin.extern_name)
    };
    let bound = names_bound_by(text, &is_declared);
    let mut paths = Vec::new();

    for sighting in sightings(text) {
        if !is_read(&sighting, module_path.is_some(), &bound, &is_declared) {
            continue;
        }

        let written = sighting.segments.join("::");
        let within: Vec<String> = module_path
            .unwrap_or_default()
            .iter()
            .chain(&sighting.modules)
            .cloned()
            .collect();
        let resolved = resolved_against(&written, &origin.extern_name, &within)?;
        let defined_at = reexports::followed(workspace, origin, &resolved)?;
        let defining_crate = defined_at
            .split("::")
            .next()
            .unwrap_or(origin.extern_name.as_str())
            .to_string();

        paths.push(SurveyedPath {
            written,
            resolved,
            defining_crate,
            defined_at,
            in_test: sighting.in_test,
            in_body: !sighting.in_use,
            site: manifest_edits::position_of(text, sighting.head_at),
            restriction: sighting.in_visibility,
        });
    }

    Ok(PathSurvey { paths })
}

/// Whether `sighting` is a path the survey reads: one relative to the file's own crate, where that is the
/// library, or one that begins with a crate's name.
fn is_read(
    sighting: &Sighting,
    in_the_library: bool,
    bound: &BTreeSet<String>,
    is_declared: &dyn Fn(&str) -> bool,
) -> bool {
    // A glob or group with nothing before it (`use *;`) names no path to resolve.
    let Some(head) = sighting.segments.first().map(String::as_str) else {
        return false;
    };
    if matches!(head, "crate" | "self" | "super") {
        return in_the_library;
    }
    !is_a_built_in_root(head) && !bound.contains(head) && (sighting.in_use || is_declared(head))
}

/// What the file itself binds: the modules it declares, what its `use` items bring into scope, and
/// the items it defines. A path starting with one of these is relative to the file, so its first
/// segment is no crate — `use Kind::*;` in a function over an `enum Kind` of the same file.
///
/// A name bound only by importing an item of the crate with that same name (`use async_trait::
/// async_trait;`), where the origin declares the crate, does not shadow the crate: see
/// [`bound_only_by_their_own_crate`].
fn names_bound_by(text: &str, is_declared: &dyn Fn(&str) -> bool) -> BTreeSet<String> {
    let mut bound = names_bound_in(text);
    for own in bound_only_by_their_own_crate(text) {
        if is_declared(&own) {
            bound.remove(&own);
        }
    }
    let items = items_of_module(text);
    bound.extend(items.defined);
    bound.extend(items.children.into_iter().map(|child| child.name));
    bound
}

/// The names `text` binds only through `use` leaves whose first segment is that same name, with at
/// least two segments and no alias — `use x::x;`, `use x::{x, Y};` — and through nothing else: no
/// `mod x`, no item `x`, no `use other::x`.
fn bound_only_by_their_own_crate(text: &str) -> BTreeSet<String> {
    let items = items_of_module(text);
    let use_paths: Vec<Vec<String>> = sightings(text)
        .into_iter()
        .filter(|sighting| sighting.in_use)
        .map(|sighting| sighting.segments)
        .collect();
    let is_own_import =
        |segments: &[String]| segments.len() >= 2 && segments.first() == segments.last();

    use_paths
        .iter()
        .filter(|segments| is_own_import(segments))
        .filter_map(|segments| segments.first())
        .filter(|name| {
            let imported_otherwise = use_paths
                .iter()
                .any(|segments| segments.last() == Some(name) && !is_own_import(segments));
            let aliased_to_it = items
                .uses
                .iter()
                .any(|leaf| leaf.alias.is_some() && leaf.bound_name() == Some(name.as_str()));
            let defined_here = items.defined.contains(name)
                || items.children.iter().any(|child| child.name == **name)
                || declares_module(text, name);
            !(imported_otherwise || aliased_to_it || defined_here)
        })
        .cloned()
        .collect()
}

/// Whether any line of `text`, at any depth, declares `mod <name>`.
fn declares_module(text: &str, name: &str) -> bool {
    text.lines().any(|line| {
        manifest_edits::after_visibility(line.trim())
            .strip_prefix("mod ")
            .is_some_and(|rest| {
                rest.trim_end_matches(|c: char| c == ';' || c == '{' || c.is_whitespace()) == name
            })
    })
}

/// `self::`, `super::` (any depth) and `crate::` resolved against `module_path` in `crate_name`,
/// by segment — never by string prefix. A path that climbs above the crate root is refused.
pub(crate) fn resolved_against(
    written: &str,
    crate_name: &str,
    module_path: &[String],
) -> Result<String> {
    let mut segments = written.split("::").map(str::trim).peekable();
    let mut rooted: Vec<&str> = vec![crate_name];

    match segments.peek().copied() {
        Some("crate") => {
            segments.next();
        }
        Some("self" | "super") => {
            rooted.extend(module_path.iter().map(String::as_str));
            if segments.peek() == Some(&"self") {
                segments.next();
            }
            while segments.peek() == Some(&"super") {
                segments.next();
                if rooted.len() == 1 {
                    return Err(malformed(format!(
                        "`{written}` climbs above the root of `{crate_name}`, which has no parent \
                         module"
                    )));
                }
                rooted.pop();
            }
        }
        _ => return Ok(segments.collect::<Vec<_>>().join("::")),
    }

    rooted.extend(segments);
    Ok(rooted.join("::"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::overlay::Overlay;

    fn a_module_path(segments: &[&str]) -> Vec<String> {
        segments.iter().map(|segment| segment.to_string()).collect()
    }

    /// The survey of `moved`, written at `origin/src/moved.rs`, over an origin with no dependencies.
    fn surveying(moved: &str) -> PathSurvey {
        surveying_over(moved, "")
    }

    /// The survey of `moved` over an origin whose manifest is `[package]` followed by
    /// `dependency_tables`.
    fn surveying_over(moved: &str, dependency_tables: &str) -> PathSurvey {
        let directory = tempfile::tempdir().expect("a temporary directory");
        std::fs::create_dir_all(directory.path().join("origin/src")).expect("the origin directory");
        std::fs::write(
            directory.path().join("origin/Cargo.toml"),
            format!("[package]\nname = \"origin\"\n\n{dependency_tables}"),
        )
        .expect("the manifest is written");
        std::fs::write(
            directory.path().join("origin/src/lib.rs"),
            "pub mod moved;\n",
        )
        .expect("the crate root is written");

        let overlay = Overlay::new();
        let workspace = Workspace {
            root: directory.path(),
            overlay: &overlay,
            fs: &tddy_fs_testing::DiskFs,
        };
        let origin = Destination::read_on(&tddy_fs_testing::DiskFs, directory.path(), "origin")
            .expect("the origin's manifest");

        survey_moved_file(&workspace, moved, &origin, &a_module_path(&["moved"]))
            .expect("the file is surveyed")
    }

    #[test]
    fn super_resolves_to_the_parent_module() {
        // Given a path written from a module two deep
        let module = a_module_path(&["outer", "inner"]);

        // When it is resolved
        let resolved = resolved_against("super::helper", "origin", &module);

        // Then it names the parent's item
        assert_eq!(
            resolved.expect("the path resolves"),
            "origin::outer::helper"
        );
    }

    #[test]
    fn super_super_climbs_two_modules() {
        // Given a path climbing twice from a module three deep
        let module = a_module_path(&["a", "b", "c"]);

        // When it is resolved
        let resolved = resolved_against("super::super::helper", "origin", &module);

        // Then it lands in the grandparent
        assert_eq!(resolved.expect("the path resolves"), "origin::a::helper");
    }

    #[test]
    fn self_resolves_to_the_module_itself() {
        // Given a `self::` path in a nested module
        let module = a_module_path(&["outer", "inner"]);

        // When it is resolved
        let resolved = resolved_against("self::local", "origin", &module);

        // Then it names an item of that module
        assert_eq!(
            resolved.expect("the path resolves"),
            "origin::outer::inner::local"
        );
    }

    #[test]
    fn crate_resolves_to_the_crate_root() {
        // Given a `crate::` path written in a module
        let module = a_module_path(&["outer"]);

        // When it is resolved
        let resolved = resolved_against("crate::config::DaemonConfig", "origin", &module);

        // Then it is rooted at the crate, whatever module it was written in
        assert_eq!(
            resolved.expect("the path resolves"),
            "origin::config::DaemonConfig"
        );
    }

    #[test]
    fn a_path_that_climbs_above_the_crate_root_is_refused() {
        // Given a module one deep, and a path climbing twice
        let module = a_module_path(&["outer"]);

        // When it is resolved
        let refusal = resolved_against("super::super::x", "origin", &module);

        // Then it is refused
        assert!(refusal
            .expect_err("the path climbs too far")
            .to_string()
            .contains("climbs above the root of `origin`"));
    }

    #[test]
    fn an_extern_path_is_left_as_written() {
        // Given a path rooted in another crate
        let module = a_module_path(&["outer"]);

        // When it is resolved
        let resolved = resolved_against("shared::Clock", "origin", &module);

        // Then it is unchanged
        assert_eq!(resolved.expect("the path resolves"), "shared::Clock");
    }

    #[test]
    fn a_use_with_nothing_before_its_glob_names_no_path() {
        // Given `use` items whose trees spell no path at all
        let moved = "use *;\nuse {*};\n";

        // When the file is surveyed
        let survey = surveying(moved);

        // Then there is nothing to resolve, and nothing went wrong
        assert_eq!(survey.paths, Vec::new());
    }

    #[test]
    fn an_item_the_file_defines_is_no_crate_for_a_nested_use() {
        // Given a function importing the variants of an enum defined in the same file
        let moved = "pub enum Kind {\n    Idle,\n}\n\npub fn idle() -> Kind {\n    use Kind::*;\n    Idle\n}\n";

        // When the file is surveyed
        let survey = surveying(moved);

        // Then `Kind` is the file's own, not a path to carry
        assert_eq!(survey.paths, Vec::new());
    }

    /// The crates a survey says the moved file names, in the order it names them.
    fn crates_named_in(survey: &PathSurvey) -> Vec<&str> {
        survey
            .paths
            .iter()
            .map(|path| path.defining_crate.as_str())
            .collect()
    }

    /// Test 16 — `use async_trait::async_trait;` binds `async_trait`, but only by importing the
    /// crate's own item: the head is the crate, and the survey reads it as one.
    #[test]
    fn a_crate_imported_under_its_own_name_is_surveyed_as_that_crate() {
        // Given a file importing the attribute under its crate's name, over an origin declaring it
        let moved = "use async_trait::async_trait;\n\n#[async_trait]\npub trait Registry {}\n";

        // When the file is surveyed
        let survey = surveying_over(moved, "[dependencies]\nasync-trait = \"0.1\"\n");

        // Then the import is a path into `async_trait`
        assert_eq!(crates_named_in(&survey), ["async_trait"]);
    }

    /// Test 17 — the rule is narrow: a module the file declares, or an import from another path,
    /// still shadows a crate of the same name.
    #[test]
    fn a_name_bound_by_a_module_an_item_or_another_import_still_shadows_the_crate() {
        for moved in [
            "mod x;\nuse x::x;\n\npub fn f() {\n    x::y();\n}\n",
            "use other::x;\n\npub fn f() {\n    x::y();\n}\n",
            "pub mod x {\n    pub fn y() {}\n}\n\npub fn f() {\n    x::y();\n}\n",
        ] {
            // Given a file binding `x` itself, over an origin declaring crates `x` and `other`
            let survey = surveying_over(moved, "[dependencies]\nx = \"1\"\nother = \"1\"\n");

            // When the file is surveyed, then no path is read as one into crate `x`
            assert!(
                !crates_named_in(&survey).contains(&"x"),
                "`x` is the file's own in {moved:?}: {:?}",
                survey.paths
            );
        }
    }

    /// Test 18 — a body path counts when the origin declares its head in any table, a
    /// target-specific one included.
    #[test]
    fn a_body_path_to_a_crate_the_origin_declares_only_for_a_target_is_surveyed() {
        // Given a body path into `libc`, declared only for unix
        let moved = "pub fn alive(pid: i32) -> bool {\n    unsafe { libc::kill(pid, 0) == 0 }\n}\n";

        // When the file is surveyed
        let survey = surveying_over(moved, "[target.'cfg(unix)'.dependencies]\nlibc = \"0.2\"\n");

        // Then the body path is a path into `libc`
        assert_eq!(crates_named_in(&survey), ["libc"]);
    }

    #[test]
    fn a_name_bound_only_by_its_own_crates_import_is_listed_and_one_bound_otherwise_is_not() {
        // Given a file importing `async_trait` and `anyhow` under their own names, and binding `x`
        // both that way and as a module
        let moved =
            "use async_trait::async_trait;\nuse anyhow::{anyhow, Context};\nmod x;\nuse x::x;\n";

        // When / Then
        assert_eq!(
            bound_only_by_their_own_crate(moved),
            BTreeSet::from(["anyhow".to_string(), "async_trait".to_string()])
        );
    }
}
