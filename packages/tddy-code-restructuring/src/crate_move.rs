//! Moving a module's file from one crate to another.
//!
//! This is the **third** transformation this package authors itself, after `extract_class` and the
//! facade `use` line — and the only one that crosses a crate boundary. rust-analyzer has no
//! cross-crate move assist, so there is nothing to delegate to: `move_symbol` and `move_file` are
//! absent from the Rust backend's supported set, `RefactorOp::to` is read nowhere on the assist
//! path, and `extract_module_to_file` names and places its own file beside the parent module. The
//! vocabulary deliberately dropped `rewrite_import_path` for having no engine behind it, and this
//! operation is not that one returning: **it is engine-informed rather than engine-performed.**
//!
//! The distinction is the whole justification, so it is worth stating precisely. Everything this
//! module decides comes from the server:
//!
//! | Decision | Source |
//! |---|---|
//! | which callers to rewrite | `textDocument/references` on the moved module's public items |
//! | what each caller's new path is | the destination crate's name from its own `Cargo.toml` |
//! | which crate a copied dependency line belongs to | the crate the moved code names, and the manifest that already declares it |
//! | whether an item is reached from outside at all | the reference set, not a text search |
//!
//! The reference set arrives through [`ModuleReferences`], which the Rust backend implements and a
//! test supplies directly — the deciding half is worth exercising against a known set rather than a
//! cold index.
//!
//! What this module authors is the *mechanical* half: a `git mv`, two manifest edits, a `pub use`
//! line, and the qualifier at the head of the moved file's own `use` declarations. None of those is
//! a code transformation an engine could have offered.
//!
//! # What the path pass is, and is not
//!
//! `extract_module` restores imports by asking the server which names went unresolved and which
//! import fixes each — it can, because the items stay in the file it is holding open. A module that
//! has left its crate cannot be typed until it is in the destination, so there is no equivalent
//! answer to ask for here, and none is invented. What this reads is every path the moved file
//! *writes* — `use` items at any depth and paths in bodies — as one path survey (`survey.rs`), each
//! resolved against the file's own module path and followed through the origin's re-exports to the
//! crate that defines what it reaches. The rewrite, the test for an edge back into the origin and the
//! destination's manifest are all derived from that one survey, so they cannot disagree about what
//! the file names.
//!
//! What it does not do is type-check: it reads shapes, so a path it cannot place — a crate this
//! workspace does not reach by a path dependency, a glob it cannot confirm — is left as written, and
//! a build after the move is what surfaces it.
//!
//! # The facade
//!
//! With `reexport`, the crate the module left keeps `pub use <new_crate>::…;` and **no caller
//! changes at all** — the same principle as `extract_module`'s in-parent facade, one level up. That
//! is what made a 23,099-line intra-package split invisible to 93 referring files, and it is what
//! makes a staged cross-crate move affordable: move first with a facade, remove the facade later
//! when the callers are ready.

use std::collections::BTreeSet;

use crate::edit::{Position, WorkspaceEdit};
use crate::plan::{Reexport, RefactorOp};
use crate::registry::Workspace;
use crate::RestructureError;

type Result<T> = std::result::Result<T, RestructureError>;

/// A refusal this operation makes on its own, before anything is written.
fn malformed(reason: impl Into<String>) -> RestructureError {
    RestructureError::MalformedPlan(reason.into())
}

/// The half of a cross-crate move only a language server can answer.
///
/// Nothing here decides *which* callers exist — it asks, which is what keeps the operation
/// engine-*informed* rather than a text search wearing an engine's clothes. The implementation that
/// matters is the Rust backend's `textDocument/references`; the seam exists because the deciding
/// half is worth testing against a known reference set rather than a cold index.
pub trait ModuleReferences {
    /// Every declaration in `file`, each with the places outside `file` that reach it.
    ///
    /// Not only the items a module path can name: the items of inline modules, the fields of its
    /// structs and the members of its `impl` blocks come back too, each with the containers it sits
    /// in ([`ItemReferences::within`]) and its [`DeclarationKind`]. The caller re-pointing paths reads
    /// only the top-level items; the widening pass reads all of them, because a field or a method
    /// the origin still names has to be `pub` once its type has left the crate.
    ///
    /// A declaration nothing outside reaches comes back with an empty list rather than being
    /// omitted, so a caller can tell "reached by nobody" from "not a declaration".
    fn outside_references(
        &mut self,
        workspace: &Workspace<'_>,
        file: &str,
    ) -> Result<Vec<ItemReferences>>;
}

/// One item of the moving module, and everywhere outside its file that names it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemReferences {
    /// The item's own name, as `mod`-level code would write it.
    pub item: String,
    /// Where it is reached from, outside the module's own file.
    pub referenced_at: Vec<Reference>,
    /// Where its name is written in the file, one-based, in characters — the position a visibility
    /// edit is addressed by, so a same-named declaration elsewhere is never the one rewritten.
    pub declared_at: Position,
    /// The containers it sits in, outermost first: an inline module's name, `impl T`,
    /// `impl Tr for T`, a struct's or an enum's name. Empty for a top-level item.
    pub within: Vec<String>,
    /// What kind of declaration it is, which decides whether a visibility can be written on it.
    pub kind: DeclarationKind,
}

/// What kind of declaration an [`ItemReferences`] is, as far as its visibility goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeclarationKind {
    /// A module-level item, or an item of an inline module — a `mod` declaration included.
    Item,
    /// A named field of a struct.
    Field,
    /// A method or associated const of an inherent `impl`.
    InherentMember,
    /// A declaration no visibility can be written on: a member of an `impl Trait for T`, an item of
    /// a `trait`, an enum variant.
    NoVisibility,
}

/// One place a moving item is named.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reference {
    /// The referring file, relative to the repository root.
    pub path: String,
    /// Where the item's own identifier starts — the position `textDocument/references` reports.
    pub at: Position,
}

mod destination;
pub use destination::*;

/// One caller this move has to re-point, and the path it needs afterwards.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CallerRewrite {
    /// The referring file, relative to the repository root.
    pub path: String,
    /// The path as the caller writes it today — e.g. `crate::host_registry::HostRegistry`.
    pub from: String,
    /// The path it needs after the move — e.g. `tddy_host_service::host_registry::HostRegistry`.
    ///
    /// The module keeps its name in the crate it arrives in, so the rewrite replaces everything
    /// *before* that name and nothing after it. That is also what makes the facade a glob rather
    /// than a per-item re-export: `pub use <new_crate>::*;` brings the module itself back into the
    /// crate root the callers already write, so with a facade this path is never needed.
    pub to: String,
}

/// Everything the operation established before it wrote anything, so a refusal can name it.
///
/// A survey is worth having as a value rather than an internal step for the same reason
/// `refuse_stranded` names each item and each referring file: when a cross-crate move is going to be
/// wrong, the useful output is *what it found*, not that it declined.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Survey {
    /// The module file being moved, relative to the repository root.
    pub source: String,
    /// Where it is going.
    pub destination: destination::Destination,
    /// Public items in the module that something outside it reaches.
    pub reached_from_outside: Vec<String>,
    /// Every caller found by `textDocument/references`, with its new path.
    pub callers: Vec<CallerRewrite>,
    /// Every declaration of the module's file, as the engine reported it — what the widening pass
    /// reads, so the server is asked once per move.
    pub declarations: Vec<ItemReferences>,
    /// The parent's glob re-export of the module, `<file>:<line>: <statement>`, when it has one: what
    /// makes a module reached with no caller to re-point.
    pub reexported_by: Option<String>,
}

/// Survey a cross-crate move without writing anything.
///
/// This is what `restructure check --deep` rehearses, and it is deliberately separable from the
/// move: the reference set *is* the blast radius, and a plan author wants it before paying for a
/// cold index and an apply.
pub fn survey(
    engine: &mut dyn ModuleReferences,
    workspace: &Workspace<'_>,
    op: &RefactorOp,
) -> Result<Survey> {
    Ok(planned(engine, workspace, op)?.1)
}

/// Resolve a cross-crate move into the multi-file edit that performs it.
///
/// The returned [`WorkspaceEdit`] carries, in this order:
///
/// 1. `FileEdit::Rename` for the module file — applied with `git mv`, so blame survives. This is the
///    first time the Rust path emits a rename; `convert_change` refused every resource operation
///    but `create` until this operation existed.
/// 2. `FileEdit::Change` for the moved file's own `use` header.
/// 3. `FileEdit::Change` for the source crate's `lib.rs`: the `mod` declaration goes, and with
///    [`Reexport::Glob`] or [`Reexport::Named`] a `pub use <new_crate>::…;` takes its place.
/// 4. `FileEdit::Change` for the destination crate's `lib.rs`: the new `mod` declaration.
/// 5. `FileEdit::Change` per caller, when no facade was asked for.
/// 6. `FileEdit::Change` per `Cargo.toml` the new shape needs: the destination's `[dependencies]`
///    gains what the moved code names; every crate that goes on naming the module — the one holding
///    the facade, and each one whose callers were re-pointed — gains a dependency on the
///    destination; and the workspace `members` list gains the destination if it is new.
///
/// With a facade, (5) is empty by construction. That is the difference between a move a reviewer can
/// read and one that touches ninety files.
///
/// Edits are addressed in the coordinates of the tree as it stands, including (2), which names the
/// module at the path it is moving *from*: [`crate::apply`] applies creations, then changes, then
/// renames, so the file is still where the plan found it when its own text is rewritten.
///
/// A single module is a cluster of one, so this is [`resolve_cluster`] over a set with one member.
/// The set is what tells a `crate::<sibling>` path that is coming along from one staying behind, and
/// a module travelling alone answers that question too — with "nothing else is coming".
pub fn resolve(
    engine: &mut dyn ModuleReferences,
    workspace: &Workspace<'_>,
    op: &RefactorOp,
) -> Result<WorkspaceEdit> {
    let moving = moving::Move::read(workspace, op)?;
    resolve_cluster(engine, workspace, &cluster::travelling_alone(&moving))
}

/// [`resolve`], as the [`Resolution`](crate::Resolution) a backend returns: the edit, and a note
/// naming the files that move with the module when it carries its directory children.
///
/// # Errors
///
/// Refuses for every reason [`resolve`] does.
pub fn resolution(
    engine: &mut dyn ModuleReferences,
    workspace: &Workspace<'_>,
    op: &RefactorOp,
) -> Result<crate::Resolution> {
    let moving = moving::Move::read(workspace, op)?;
    cluster_resolution(engine, workspace, &cluster::travelling_alone(&moving))
}

/// [`resolve_cluster`], as the [`Resolution`](crate::Resolution) a backend returns, with
/// [`carried::carried_notes`] in its notes.
///
/// # Errors
///
/// Refuses for every reason [`resolve_cluster`] does.
pub fn cluster_resolution(
    engine: &mut dyn ModuleReferences,
    workspace: &Workspace<'_>,
    cluster: &MovingCluster,
) -> Result<crate::Resolution> {
    let (edit, report) = cluster::resolved_cluster(engine, workspace, cluster)?;
    let mut notes = carried::carried_notes(workspace, cluster)?;
    notes.extend(test_modules::notes_of(engine, workspace, cluster)?);
    notes.extend(bazel_deps::lock_file_note(workspace, &edit)?);
    Ok(crate::Resolution {
        report,
        notes,
        ..crate::Resolution::of(edit)
    })
}

/// The survey, plus the exact spans each caller rewrite replaces.
///
/// One pass answers both questions, because they are the same question: a caller is only in the
/// survey because a path in it names the module, and that path *is* the span to replace.
fn planned(
    engine: &mut dyn ModuleReferences,
    workspace: &Workspace<'_>,
    op: &RefactorOp,
) -> Result<(moving::Move, Survey, Vec<PlannedRewrite>)> {
    let moving = moving::Move::read(workspace, op)?;
    let travelling = BTreeSet::from([moving.source.clone()]);
    let (survey, rewrites) = surveyed(engine, workspace, &moving, &travelling)?;
    Ok((moving, survey, rewrites))
}

/// One module's callers, surveyed against the **post-move** shape of the set it travels in.
///
/// `travelling` is every file the operation is moving, the module's own included. A reference
/// sitting in one of them is not a caller to re-point: that file is moving too, and its own header
/// pass is what re-points the path — re-pointing it here as well would author two edits over the
/// same span. For a module travelling alone the set is its own file, which the engine already
/// leaves out, so nothing about a single-module move changes.
pub(crate) fn surveyed(
    engine: &mut dyn ModuleReferences,
    workspace: &Workspace<'_>,
    moving: &moving::Move,
    travelling: &BTreeSet<String>,
) -> Result<(Survey, Vec<PlannedRewrite>)> {
    surveyed_in(engine, workspace, moving, &moving.source, travelling)
}

/// [`surveyed`] for one file of the module's tree: the module's own, or a child it carries. The
/// survey names the module's `source` whichever file is asked about, because it describes the
/// move; the rewrites are the file's own callers.
pub(crate) fn surveyed_in(
    engine: &mut dyn ModuleReferences,
    workspace: &Workspace<'_>,
    moving: &moving::Move,
    file: &str,
    travelling: &BTreeSet<String>,
) -> Result<(Survey, Vec<PlannedRewrite>)> {
    let mut reached = Vec::new();
    let mut callers = Vec::new();
    let mut rewrites = Vec::new();

    let declarations = engine.outside_references(workspace, file)?;
    for item in declarations
        .iter()
        .filter(|item| is_path_reached(item))
        .cloned()
    {
        let outside_the_set: Vec<Reference> = item
            .referenced_at
            .into_iter()
            .filter(|reference| !travelling.contains(&reference.path))
            .collect();
        if outside_the_set.is_empty() {
            continue;
        }
        reached.push(item.item.clone());

        survey_reference(
            workspace,
            moving,
            &mut callers,
            &mut rewrites,
            outside_the_set,
        )?;
    }

    if moving.reexport == Reexport::None {
        for (caller, rewrite) in
            glob_callers::repointed(workspace, moving, file, &declarations, travelling)?
        {
            callers.push(caller);
            rewrites.push(rewrite);
        }
    }

    reached.sort();
    reached.dedup();

    let survey = Survey {
        source: moving.source.clone(),
        destination: moving.destination.clone(),
        reached_from_outside: reached,
        callers,
        declarations,
        reexported_by: widening::glob::reexport_of(workspace, &moving.home)?,
    };

    Ok((survey, rewrites))
}

/// The caller and planned rewrites that re-point one reached item's outside references to the moving item.
fn survey_reference(
    workspace: &Workspace<'_>,
    moving: &Move,
    callers: &mut Vec<CallerRewrite>,
    rewrites: &mut Vec<PlannedRewrite>,
    outside_the_set: Vec<Reference>,
) -> Result<()> {
    for reference in outside_the_set {
        let text = workspace.read(&reference.path)?;
        let written = header::written_path_at(&text, reference.at)?;

        // A name in a group is written without what the group writes before its brace: the module
        // in `use origin::module::{Item};` is read from the statement.
        let from = use_group::path_in_its_group(&text, &written.span).unwrap_or(written.text);

        // A reference reached through a name the file bound earlier writes no path to rewrite:
        // its own `use` declaration is a reference too, and re-pointing that one is what moves
        // the binding. Rewriting the bare name here would rewrite an identifier, not a path.
        let Some(to) = header::repointed(&from, &reference.path, moving) else {
            continue;
        };

        callers.push(CallerRewrite {
            path: reference.path.clone(),
            from,
            to: to.clone(),
        });
        rewrites.push(PlannedRewrite {
            path: reference.path,
            span: written.span,
            to,
        });
    }
    Ok(())
}

/// Whether a declaration is one a module path names directly: a top-level item. Only those have
/// callers to re-point and belong in the survey's count.
fn is_path_reached(item: &ItemReferences) -> bool {
    item.kind == DeclarationKind::Item && item.within.is_empty()
}

/// One path a caller writes, and the span of it to replace.
pub(crate) struct PlannedRewrite {
    pub(crate) path: String,
    pub(crate) span: std::ops::Range<usize>,
    pub(crate) to: String,
}

mod moving;
pub(crate) use moving::*;

pub(crate) mod widening;

mod refusals;
pub(crate) use refusals::*;

pub(crate) mod header;

pub(crate) mod reexports;

pub(crate) mod source_scan;

pub(crate) mod module_files;

mod bazel_deps;

pub(crate) mod dependents;

pub(crate) mod contract_crates;

#[cfg(test)]
mod contract_crates_tests;
#[cfg(test)]
mod shared_fixtures_tests;
#[cfg(test)]
mod dependent_destination_tests;
#[cfg(test)]
mod dependents_tests;
#[cfg(test)]
mod glob_callers_tests;
#[cfg(test)]
mod interface_destination_tests;
#[cfg(test)]
mod interface_origin_tests;
#[cfg(test)]
mod new_interface_tests;
#[cfg(test)]
mod package_lists_tests;
pub(crate) mod sharers;

pub(crate) mod unlisted;

mod interface_destination;

mod interface_origin;

mod glob_callers;

mod build_file;

mod carried;

mod test_modules;

mod moved_test;
pub(crate) use moved_test::test_binary_resolution;

pub(crate) mod survey;

mod module_home;
pub use module_home::*;

mod preconditions;
pub use preconditions::*;

mod cluster;
pub use cluster::*;

mod new_crate;
mod new_interface;
mod package_lists;
pub use new_crate::NewCrate;
#[cfg(test)]
mod manifest_pass_tests;
#[cfg(test)]
mod new_crate_tests;

mod test_binary;
pub use test_binary::*;

pub(crate) mod manifest_edits;
pub(crate) use manifest_edits::normalized;

pub(crate) mod use_group;

/// The `pub use` line a facade leaves in the crate the module left.
///
/// [`Reexport::Named`] names only the items something outside reaches, which the survey already
/// knows. [`Reexport::None`] leaves nothing, and then every caller in the survey is rewritten
/// instead. [`Reexport::Glob`] is not written here: a plan's globs are one grouped line per
/// destination ([`facade_lines_for_plan`]), so a single operation cannot write its own, and `None`
/// is returned for it.
pub fn facade_line(
    destination: &destination::Destination,
    reexport: Reexport,
    reached: &[String],
) -> Option<String> {
    let crate_name = destination.outside_path();
    match reexport {
        // A group is ordered and de-duplicated so the same survey always writes the same line: the
        // reference set arrives in whatever order the server listed it, and a facade that reordered
        // itself between runs would show up as a diff nobody asked for.
        Reexport::Named => {
            let named: BTreeSet<&str> = reached.iter().map(String::as_str).collect();
            if named.is_empty() {
                return None;
            }
            Some(format!(
                "pub use {crate_name}::{{{}}};",
                named.into_iter().collect::<Vec<_>>().join(", ")
            ))
        }
        // A glob facade is grouped per destination by `facade_lines_for_plan`, which the writers call.
        // `outside` is refused for a cross-crate move when the plan is read.
        Reexport::Glob | Reexport::None | Reexport::Outside => None,
    }
}

/// One module a plan moved, as its facade names it: where it went, and the visibility its `mod`
/// declaration had in the file the facade replaces it in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct FacadeEntry {
    pub(crate) destination: destination::Destination,
    /// As the declaration wrote it — `pub`, `pub(crate)`, …, or empty for a private one.
    pub(crate) visibility: String,
    pub(crate) module: String,
}

/// The facade lines a whole plan's cross-crate moves leave in the origin's root: **one grouped
/// `<visibility> use <dest>::{a, b};` per destination crate and visibility**, naming the modules
/// that moved there, in the order each pair is first moved into and with the modules sorted.
///
/// A root glob per operation re-exported the destination's whole root — shadowing any name the
/// origin already binds (`hidden_glob_reexports`) and repeating itself once per operation (`unused
/// import`). Naming what moved can do neither. The visibility is the declaration's own, so a facade
/// never makes a module more visible than it was.
pub(crate) fn facade_lines_for_plan(moved: &[FacadeEntry]) -> Vec<String> {
    let mut groups: Vec<(String, &str, BTreeSet<&str>)> = Vec::new();
    for entry in moved {
        let name = entry.destination.outside_path();
        let visibility = entry.visibility.as_str();
        match groups
            .iter_mut()
            .find(|(known, seen, _)| *known == name && *seen == visibility)
        {
            Some((_, _, modules)) => {
                modules.insert(&entry.module);
            }
            None => groups.push((name, visibility, BTreeSet::from([entry.module.as_str()]))),
        }
    }

    groups
        .into_iter()
        .map(|(crate_name, visibility, modules)| {
            let keyword = if visibility.is_empty() {
                "use".to_string()
            } else {
                format!("{visibility} use")
            };
            let named = modules.into_iter().collect::<Vec<_>>();
            match named.as_slice() {
                [only] => format!("{keyword} {crate_name}::{only};"),
                _ => format!("{keyword} {crate_name}::{{{}}};", named.join(", ")),
            }
        })
        .collect()
}

#[cfg(test)]
mod facade_tests {
    use super::*;

    fn a_destination(extern_name: &str) -> destination::Destination {
        destination::Destination {
            dir: format!("crates/{extern_name}"),
            package: extern_name.to_string(),
            extern_name: extern_name.to_string(),
            kind: destination::DestinationKind::Crate,
        }
    }

    /// `module` moved into `extern_name`, declared `visibility` where it was.
    fn moved_into(extern_name: &str, visibility: &str, module: &str) -> FacadeEntry {
        FacadeEntry {
            destination: a_destination(extern_name),
            visibility: visibility.to_string(),
            module: module.to_string(),
        }
    }

    #[test]
    fn three_modules_moved_to_one_destination_leave_one_grouped_line() {
        // Given a plan that moved three modules into `kernel`, in no particular order
        let moved = [
            moved_into("kernel", "pub", "config"),
            moved_into("kernel", "pub", "auth"),
            moved_into("kernel", "pub", "paths"),
        ];

        // Then the origin is left one line naming all three, sorted
        assert_eq!(
            facade_lines_for_plan(&moved),
            vec!["pub use kernel::{auth, config, paths};".to_string()]
        );
    }

    #[test]
    fn two_destinations_leave_one_line_each_in_the_order_they_were_first_moved_into() {
        let moved = [
            moved_into("sandbox", "pub", "runtime"),
            moved_into("kernel", "pub", "config"),
            moved_into("sandbox", "pub", "jail"),
        ];

        assert_eq!(
            facade_lines_for_plan(&moved),
            vec![
                "pub use sandbox::{jail, runtime};".to_string(),
                "pub use kernel::config;".to_string(),
            ]
        );
    }

    #[test]
    fn modules_of_two_visibilities_moved_to_one_destination_leave_one_line_per_visibility() {
        // Given a plan that moved a `pub(crate)`, a private and two `pub` modules into `kernel`
        let moved = [
            moved_into("kernel", "pub(crate)", "paths"),
            moved_into("kernel", "pub", "config"),
            moved_into("kernel", "", "secrets"),
            moved_into("kernel", "pub", "auth"),
        ];

        // Then each visibility keeps its own line, a private one as a plain `use`
        assert_eq!(
            facade_lines_for_plan(&moved),
            vec![
                "pub(crate) use kernel::paths;".to_string(),
                "pub use kernel::{auth, config};".to_string(),
                "use kernel::secrets;".to_string(),
            ]
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::edit::{FileEdit, WorkspaceEdit};
    use crate::plan::{Anchor, RefactorKind};

    const ROOT_MANIFEST: &str = "Cargo.toml";
    const ORIGIN_MANIFEST: &str = "packages/tddy-daemon/Cargo.toml";
    const ORIGIN_ROOT: &str = "packages/tddy-daemon/src/lib.rs";
    const MODULE: &str = "packages/tddy-daemon/src/host_registry.rs";
    const CALLER: &str = "packages/tddy-daemon/src/runtime.rs";
    const DESTINATION_MANIFEST: &str = "packages/tddy-host-service/Cargo.toml";
    const DESTINATION_ROOT: &str = "packages/tddy-host-service/src/lib.rs";
    const MOVED_TO: &str = "packages/tddy-host-service/src/host_registry.rs";

    fn a_move_of(module: &str, to: &str) -> RefactorOp {
        RefactorOp {
            id: None,
            op: RefactorKind::MoveModuleToCrate,
            anchor: Anchor::Symbol {
                file: format!("packages/tddy-daemon/src/{module}.rs"),
                path: module.to_string(),
            },
            name: None,
            to: Some(to.to_string()),
            variant: None,
            with_private_deps: false,
            reexport: None,
            to_file: false,
            also: Vec::new(),
            group: None,
            type_: None,
            expr: None,
            order: Vec::new(),
            canonical_paths: false,
            to_type: None,
            callee: None,
            action: None,
        }
    }

    fn a_destination_named(package: &str) -> destination::Destination {
        destination::Destination {
            dir: format!("packages/{package}"),
            package: package.to_string(),
            extern_name: package.replace('-', "_"),
            kind: destination::DestinationKind::Crate,
        }
    }

    /// A repository holding the crate a module is leaving, the crate it is going to, and a caller.
    ///
    /// Every file is real because everything this operation decides, it reads: the two declared
    /// package names, the `mod` line it replaces, the `use` header it re-points, the caller's own
    /// text and both manifests. A fixture that left any of them out would be testing a different
    /// operation.
    struct AWorkspace {
        root: tempfile::TempDir,
        overlay: crate::Overlay,
    }

    fn a_workspace_with_two_crates() -> AWorkspace {
        AWorkspace {
            root: tempfile::tempdir().unwrap(),
            overlay: crate::Overlay::default(),
        }
        .with(
            ROOT_MANIFEST,
            "[workspace]\nmembers = [\n    \"packages/tddy-daemon\",\n]\n",
        )
        .with(
            ORIGIN_MANIFEST,
            "[package]\nname = \"tddy-daemon\"\n\n[dependencies]\ntddy-lsp = { path = \"../tddy-lsp\" }\n",
        )
        .with(ORIGIN_ROOT, "//! The daemon.\n\nmod host_registry;\nmod runtime;\n")
        .with(
            MODULE,
            "use tddy_lsp::Client;\n\npub struct HostRegistry {\n    client: Client,\n}\n",
        )
        .with(
            CALLER,
            "use crate::host_registry::HostRegistry;\n\npub fn boot(registry: &HostRegistry) {}\n",
        )
        .with(
            DESTINATION_MANIFEST,
            "[package]\nname = \"tddy-host-service\"\n\n[dependencies]\nserde = \"1\"\n",
        )
        .with(DESTINATION_ROOT, "//! The host service.\n\n")
    }

    impl AWorkspace {
        fn with(self, path: &str, text: &str) -> Self {
            let absolute = self.root.path().join(path);
            std::fs::create_dir_all(absolute.parent().unwrap()).unwrap();
            std::fs::write(absolute, text).unwrap();
            self
        }

        fn read(&self, path: &str) -> String {
            std::fs::read_to_string(self.root.path().join(path)).unwrap()
        }

        fn workspace(&self) -> Workspace<'_> {
            Workspace {
                root: self.root.path(),
                overlay: &self.overlay,
                fs: &tddy_fs_testing::DiskFs,
            }
        }
    }

    /// A reference set standing in for `textDocument/references`.
    ///
    /// A fake rather than a mock: it answers the one question the engine answers, and the deciding
    /// half under test cannot tell it from the Rust backend's own implementation.
    struct AKnownReferenceSet {
        items: Vec<ItemReferences>,
    }

    fn a_reference_set(items: Vec<ItemReferences>) -> AKnownReferenceSet {
        AKnownReferenceSet { items }
    }

    impl ModuleReferences for AKnownReferenceSet {
        fn outside_references(
            &mut self,
            _workspace: &Workspace<'_>,
            _file: &str,
        ) -> Result<Vec<ItemReferences>> {
            Ok(self.items.clone())
        }
    }

    /// Every place `file` names `item`, as the server would report them — the import that binds the
    /// name and each use of it.
    fn references_to(item: &str, file: &str, workspace: &AWorkspace) -> ItemReferences {
        let text = workspace.read(file);
        let declaration = workspace.read(MODULE);
        ItemReferences {
            item: item.to_string(),
            declared_at: manifest_edits::position_of(
                &declaration,
                declaration
                    .find(item)
                    .expect("the module declares the item"),
            ),
            within: Vec::new(),
            kind: DeclarationKind::Item,
            referenced_at: text
                .match_indices(item)
                .map(|(offset, _)| Reference {
                    path: file.to_string(),
                    at: manifest_edits::position_of(&text, offset),
                })
                .collect(),
        }
    }

    /// What a file contains once the move's edits for it are applied.
    fn applied(edit: &WorkspaceEdit, path: &str, workspace: &AWorkspace) -> String {
        let edits = edit
            .changes
            .iter()
            .find_map(|change| match change {
                FileEdit::Change {
                    path: changed,
                    edits,
                } if changed == path => Some(edits.clone()),
                _ => None,
            })
            .unwrap_or_else(|| panic!("the move changed nothing in {path}"));

        crate::apply::edited(workspace.read(path), &edits).expect("the edits apply")
    }

    /// Every file the move changes, in the order it reports them.
    fn changed(edit: &WorkspaceEdit) -> Vec<&str> {
        edit.changes
            .iter()
            .filter_map(|change| match change {
                FileEdit::Change { path, .. } => Some(path.as_str()),
                _ => None,
            })
            .collect()
    }

    /// Every file the move renames, as `from` → `to`.
    fn renames(edit: &WorkspaceEdit) -> Vec<(&str, &str)> {
        edit.changes
            .iter()
            .filter_map(|change| match change {
                FileEdit::Rename { from, to } => Some((from.as_str(), to.as_str())),
                _ => None,
            })
            .collect()
    }

    /// A directory name is not a crate name: `packages/tddy-host-service` may declare any
    /// `[package] name`, and a caller's `use` path needs the declared one. Reading the manifest is
    /// the only correct source, so a destination with no manifest is a plan defect rather than a
    /// crate to scaffold.
    #[test]
    fn refuses_a_destination_with_no_manifest() {
        // Given
        let root = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(root.path().join("packages/tddy-host-service")).unwrap();

        // When
        let outcome = destination::Destination::read_on(
            &tddy_fs_testing::DiskFs,
            root.path(),
            "packages/tddy-host-service",
        );

        // Then
        assert_refusal(outcome)
            .naming("packages/tddy-host-service")
            .naming("Cargo.toml");
    }

    /// The `use` path a caller needs is the declared package name with hyphens turned into
    /// underscores — not the directory name, and not the package name verbatim.
    #[test]
    fn reads_the_extern_name_from_the_declared_package_name() {
        // Given
        let root = tempfile::tempdir().unwrap();
        let dir = root.path().join("packages/host-svc");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("Cargo.toml"),
            "[package]\nname = \"tddy-host-service\"\nversion = \"0.1.0\"\nedition = \"2021\"\n",
        )
        .unwrap();

        // When
        let destination = destination::Destination::read_on(
            &tddy_fs_testing::DiskFs,
            root.path(),
            "packages/host-svc",
        )
        .unwrap();

        // Then
        assert_eq!(destination.package, "tddy-host-service");
        assert_eq!(destination.extern_name, "tddy_host_service");
    }

    /// A named facade re-exports only what something outside actually reaches, which the survey
    /// already knows — naming an item nothing reaches would force it public for no caller.
    #[test]
    fn writes_a_named_facade_covering_only_what_is_reached() {
        // Given
        let destination = a_destination_named("tddy-host-service");
        let reached = vec!["HostRegistry".to_string(), "FileHostRegistry".to_string()];

        // When
        let line = facade_line(&destination, Reexport::Named, &reached);

        // Then
        assert_eq!(
            line.as_deref(),
            Some("pub use tddy_host_service::{FileHostRegistry, HostRegistry};")
        );
    }

    /// Without a facade there is nothing to leave behind, and every caller is rewritten instead.
    #[test]
    fn writes_no_facade_when_none_was_asked_for() {
        // Given
        let destination = a_destination_named("tddy-host-service");

        // When
        let line = facade_line(&destination, Reexport::None, &["HostRegistry".to_string()]);

        // Then
        assert_eq!(line, None);
    }

    /// The survey is the blast radius, and it is worth having before paying for a cold index: a plan
    /// author wants to know which callers a move touches while the plan is still editable.
    ///
    /// The caller names the item twice — once in the `use` that binds it and once where it is used —
    /// and only the path is a rewrite. Re-pointing the import is what moves the bare name with it.
    #[test]
    fn surveys_the_callers_a_move_would_rewrite() {
        // Given
        let workspace = a_workspace_with_two_crates();
        let mut engine = a_reference_set(vec![references_to("HostRegistry", CALLER, &workspace)]);
        let op = a_move_of("host_registry", "packages/tddy-host-service");

        // When
        let outcome = survey(&mut engine, &workspace.workspace(), &op);

        // Then
        let found = outcome.expect("a survey reports what it found");
        assert_eq!(found.source, MODULE);
        assert_eq!(found.destination.package, "tddy-host-service");
        assert_eq!(found.reached_from_outside, vec!["HostRegistry"]);
        assert_eq!(
            found.callers,
            vec![CallerRewrite {
                path: CALLER.to_string(),
                from: "crate::host_registry::HostRegistry".to_string(),
                to: "tddy_host_service::host_registry::HostRegistry".to_string(),
            }]
        );
    }

    /// With a facade the caller list is empty by construction — that is the difference between a
    /// move a reviewer can read and one that touches ninety files.
    #[test]
    fn resolves_a_faceded_move_without_touching_a_single_caller() {
        // Given
        let workspace = a_workspace_with_two_crates();
        let mut engine = a_reference_set(vec![references_to("HostRegistry", CALLER, &workspace)]);
        let mut op = a_move_of("host_registry", "packages/tddy-host-service");
        op.reexport = Some(Reexport::Glob);

        // When
        let outcome = resolve(&mut engine, &workspace.workspace(), &op);

        // Then
        let edit = outcome.expect("a faceded move resolves");
        assert_eq!(
            renames(&edit),
            vec![(MODULE, MOVED_TO)],
            "the module's file is moved with git mv"
        );
        assert_eq!(
            changed(&edit),
            vec![
                ORIGIN_ROOT,
                DESTINATION_ROOT,
                DESTINATION_MANIFEST,
                ORIGIN_MANIFEST,
                ROOT_MANIFEST
            ],
            "a faceded move re-points no caller"
        );
    }

    /// Without a facade the callers are the move: each path that named the module through the crate
    /// it left names the crate it arrived in instead, and the name bound by the import moves with it
    /// untouched.
    #[test]
    fn re_points_every_caller_when_no_facade_was_asked_for() {
        // Given
        let workspace = a_workspace_with_two_crates();
        let mut engine = a_reference_set(vec![references_to("HostRegistry", CALLER, &workspace)]);
        let op = a_move_of("host_registry", "packages/tddy-host-service");

        // When
        let edit = resolve(&mut engine, &workspace.workspace(), &op).expect("the move resolves");

        // Then
        assert_eq!(
            applied(&edit, CALLER, &workspace),
            "use tddy_host_service::host_registry::HostRegistry;\n\n\
             pub fn boot(registry: &HostRegistry) {}\n"
        );
    }

    /// A facade naming the module takes the place of the `mod` line, so every path that reached the module
    /// through the crate root still resolves and no caller is rewritten at all.
    #[test]
    fn leaves_a_glob_facade_where_the_module_was_declared() {
        // Given
        let workspace = a_workspace_with_two_crates();
        let mut engine = a_reference_set(vec![references_to("HostRegistry", CALLER, &workspace)]);
        let mut op = a_move_of("host_registry", "packages/tddy-host-service");
        op.reexport = Some(Reexport::Glob);

        // When
        let edit = resolve(&mut engine, &workspace.workspace(), &op).expect("the move resolves");

        // Then
        assert_eq!(
            applied(&edit, ORIGIN_ROOT, &workspace),
            "//! The daemon.\n\nuse tddy_host_service::host_registry;\nmod runtime;\n"
        );
    }

    /// Nothing is left behind without a facade: the declaration goes, and the callers carry the
    /// move instead.
    #[test]
    fn takes_the_module_declaration_out_of_the_crate_it_left() {
        // Given
        let workspace = a_workspace_with_two_crates();
        let mut engine = a_reference_set(vec![references_to("HostRegistry", CALLER, &workspace)]);
        let op = a_move_of("host_registry", "packages/tddy-host-service");

        // When
        let edit = resolve(&mut engine, &workspace.workspace(), &op).expect("the move resolves");

        // Then
        assert_eq!(
            applied(&edit, ORIGIN_ROOT, &workspace),
            "//! The daemon.\n\nmod runtime;\n"
        );
    }

    /// `pub mod`, because the module keeps its name and its callers keep writing it — which only
    /// resolves from another crate if the module is public, and is also what a glob facade needs to
    /// have something to re-export.
    #[test]
    fn declares_the_module_in_the_crate_it_arrives_in() {
        // Given
        let workspace = a_workspace_with_two_crates();
        let mut engine = a_reference_set(vec![references_to("HostRegistry", CALLER, &workspace)]);
        let op = a_move_of("host_registry", "packages/tddy-host-service");

        // When
        let edit = resolve(&mut engine, &workspace.workspace(), &op).expect("the move resolves");

        // Then
        assert_eq!(
            applied(&edit, DESTINATION_ROOT, &workspace),
            "//! The host service.\n\npub mod host_registry;\n"
        );
    }

    /// The moved code's `crate::` paths named the crate it left; in the destination they would name
    /// the destination. Only the qualifier changes, and only in the file's own `use` header.
    #[test]
    fn re_points_the_moved_header_at_the_crate_the_module_left() {
        // Given
        let workspace = a_workspace_with_two_crates().with(
            MODULE,
            "use crate::runtime::Clock;\n\npub struct HostRegistry {\n    clock: Clock,\n}\n",
        );
        let mut engine = a_reference_set(Vec::new());
        let op = a_move_of("host_registry", "packages/tddy-host-service");

        // When
        let edit = resolve(&mut engine, &workspace.workspace(), &op).expect("the move resolves");

        // Then
        assert_eq!(
            applied(&edit, MODULE, &workspace),
            "use tddy_daemon::runtime::Clock;\n\npub struct HostRegistry {\n    clock: Clock,\n}\n"
        );
    }

    /// A dependency travels with the code that names it, copied from the manifest that already
    /// declares it — a version this operation invented would be a fact about the world it has no way
    /// to know.
    #[test]
    fn carries_the_dependencies_the_moved_code_names_into_the_destination() {
        // Given
        let workspace = a_workspace_with_two_crates();
        let mut engine = a_reference_set(Vec::new());
        let op = a_move_of("host_registry", "packages/tddy-host-service");

        // When
        let edit = resolve(&mut engine, &workspace.workspace(), &op).expect("the move resolves");

        // Then
        assert_eq!(
            applied(&edit, DESTINATION_MANIFEST, &workspace),
            "[package]\nname = \"tddy-host-service\"\n\n[dependencies]\nserde = \"1\"\n\
             tddy-lsp = { path = \"../tddy-lsp\" }\n"
        );
    }

    /// A crate the workspace does not list is a crate cargo does not build, so a move into one that
    /// is new to the members list adds it.
    #[test]
    fn adds_the_destination_crate_to_the_workspace_members() {
        // Given
        let workspace = a_workspace_with_two_crates();
        let mut engine = a_reference_set(Vec::new());
        let op = a_move_of("host_registry", "packages/tddy-host-service");

        // When
        let edit = resolve(&mut engine, &workspace.workspace(), &op).expect("the move resolves");

        // Then
        assert_eq!(
            applied(&edit, ROOT_MANIFEST, &workspace),
            "[workspace]\nmembers = [\n    \"packages/tddy-daemon\",\n    \
             \"packages/tddy-host-service\",\n]\n"
        );
    }

    /// The facade names the crate the module moved to, so the crate holding it has to depend on
    /// that crate. A tree that reads correctly and does not build is the worst outcome this
    /// operation can produce, and this is the manifest that decides which one it is.
    #[test]
    fn makes_the_crate_keeping_the_facade_depend_on_the_one_it_moved_to() {
        // Given
        let workspace = a_workspace_with_two_crates();
        let mut engine = a_reference_set(vec![references_to("HostRegistry", CALLER, &workspace)]);
        let mut op = a_move_of("host_registry", "packages/tddy-host-service");
        op.reexport = Some(Reexport::Glob);

        // When
        let edit = resolve(&mut engine, &workspace.workspace(), &op).expect("the move resolves");

        // Then
        assert_eq!(
            applied(&edit, ORIGIN_MANIFEST, &workspace),
            "[package]\nname = \"tddy-daemon\"\n\n[dependencies]\n\
             tddy-lsp = { path = \"../tddy-lsp\" }\n\
             tddy-host-service = { path = \"../tddy-host-service\" }\n"
        );
    }

    /// The same cycle without a facade: the caller this operation re-points makes its own crate
    /// depend on the destination, and the moved code naming the crate it left points the dependency
    /// straight back.
    #[test]
    fn refuses_a_move_whose_re_pointed_caller_would_close_a_dependency_cycle() {
        // Given
        let workspace = a_workspace_with_two_crates().with(
            MODULE,
            "use crate::runtime::Clock;\n\npub struct HostRegistry {\n    clock: Clock,\n}\n",
        );
        let mut engine = a_reference_set(vec![references_to("HostRegistry", CALLER, &workspace)]);
        let op = a_move_of("host_registry", "packages/tddy-host-service");

        // When
        let outcome = resolve(&mut engine, &workspace.workspace(), &op);

        // Then
        assert_refusal(outcome).naming("tddy_daemon::runtime::Clock");
    }

    /// A facade makes the crate the module left depend on the destination. If the moved code still
    /// names the crate it left, the destination depends on it back — and cargo refuses that pair
    /// with an error naming neither the module nor the operation that produced it.
    #[test]
    fn refuses_a_faceded_move_the_moved_code_would_make_cyclic() {
        // Given
        let workspace = a_workspace_with_two_crates().with(
            MODULE,
            "use crate::runtime::Clock;\n\npub struct HostRegistry {\n    clock: Clock,\n}\n",
        );
        let mut engine = a_reference_set(Vec::new());
        let mut op = a_move_of("host_registry", "packages/tddy-host-service");
        op.reexport = Some(Reexport::Glob);

        // When
        let outcome = resolve(&mut engine, &workspace.workspace(), &op);

        // Then
        assert_refusal(outcome).naming("tddy_daemon::runtime::Clock");
    }

    /// A module the crate root does not declare is not that crate's to move, and finding out at
    /// `git mv` time would leave the tree half-moved.
    #[test]
    fn refuses_a_module_the_crate_root_does_not_declare() {
        // Given
        let workspace =
            a_workspace_with_two_crates().with(ORIGIN_ROOT, "//! The daemon.\n\nmod runtime;\n");
        let mut engine = a_reference_set(Vec::new());
        let op = a_move_of("host_registry", "packages/tddy-host-service");

        // When
        let outcome = resolve(&mut engine, &workspace.workspace(), &op);

        // Then
        assert_refusal(outcome).naming("declares no `mod host_registry`");
    }

    /// `path = "../tddy-lsp"` reads from the directory of the manifest that carries it, so a line
    /// copied into a crate one level deeper has to be re-anchored or it points somewhere else.
    #[test]
    fn re_anchors_a_path_dependency_on_the_crate_that_receives_it() {
        // Given
        let declared = "tddy-lsp = { path = \"../tddy-lsp\" }";

        // When
        let carried = manifest_edits::re_anchored(
            declared,
            "packages/tddy-daemon",
            "packages/services/hosts",
        );

        // Then
        assert_eq!(carried, "tddy-lsp = { path = \"../../tddy-lsp\" }");
    }

    /// A refusal is only useful if it names what made it refuse.
    struct ARefusal(RestructureError);

    fn assert_refusal<T: std::fmt::Debug>(outcome: Result<T>) -> ARefusal {
        match outcome {
            Err(error) => ARefusal(error),
            Ok(value) => panic!("expected a refusal but the move resolved: {value:?}"),
        }
    }

    impl ARefusal {
        fn naming(self, fragment: &str) -> Self {
            let said = self.0.to_string();
            assert!(
                said.contains(fragment),
                "expected the refusal to name `{fragment}`, it said: {said}"
            );
            self
        }
    }
}
