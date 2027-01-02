use crate::crate_move::destination;
use crate::plan::RefactorOp;

use crate::edit::WorkspaceEdit;

use super::Result;

use crate::registry::Workspace;

use super::ModuleReferences;

use std::collections::{BTreeMap, BTreeSet};

use crate::plan::Reexport;

use super::module_home;

use super::new_crate::{self, NewCrate};

use super::contract_crates::{CarriedInterfaces, Crossing};
use super::dependents::Dependents;
use super::interface_destination::{self, Naming};
use super::malformed;
use crate::crate_move::{carried, moving, test_modules};
use crate::edit::{FileEdit, TextEdit, VisibilityChange};

/// A set of modules that move to one destination **as a single unit**.
///
/// `move_module_to_crate` models one module, and that is why a mutually-referencing subsystem
/// cannot move: the header pass re-points every `crate::` path at the *origin*, so a reference to a
/// sibling that is also moving becomes a `destination → origin` edge; and the reference survey runs
/// against a tree where the siblings have not moved, so moving one rewrites the others' callers
/// before they are correct. Between the first operation and the last the tree does not compile,
/// which is why there is no intermediate state to verify against.
///
/// `#unbundle` node 3 moved **0 of 4** entangled modules for exactly this reason.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MovingCluster {
    /// Every module in the set, in the order the plan named them.
    pub members: Vec<module_home::ModuleHome>,
    /// Where they are all going.
    pub destination: destination::Destination,
    /// What each leaves behind in the crate it left.
    pub reexport: Reexport,
    /// The crate the move creates at the destination, when its plan line names one with `name`.
    pub creates: Option<NewCrate>,
}

impl MovingCluster {
    /// The module paths moving together, as a `crate::`-relative path would write them.
    ///
    /// This is what the header pass needs in order to tell a sibling that is coming along from one
    /// that is staying behind — the distinction the single-module model cannot express.
    #[must_use]
    pub fn co_moving(&self) -> BTreeSet<String> {
        self.members
            .iter()
            .map(|member| member.path.join("::"))
            .collect()
    }
}

/// The cluster a single module makes on its own.
///
/// A module travelling alone still has to answer the co-moving question — with "nothing else is
/// coming" — so [`resolve`](super::resolve) is this cluster resolved rather than a second
/// implementation of the same operation beside it.
pub(crate) fn travelling_alone(moving: &moving::Move) -> MovingCluster {
    MovingCluster {
        members: vec![moving.home.clone()],
        destination: moving.destination.clone(),
        reexport: moving.reexport,
        creates: moving.creates.clone(),
    }
}

/// The cluster a `move_cluster_to_crate` operation names: its anchor is the first member and
/// `also` the rest, so every member is addressed the way a single move addresses its one module.
///
/// Read here rather than in the backend, so what a plan means stays where the plan's own
/// vocabulary is honoured. Refuses for every reason resolving one member's home does, and for a
/// destination the operation does not name.
pub(crate) fn named_by(workspace: &Workspace<'_>, op: &RefactorOp) -> Result<MovingCluster> {
    let mut members = Vec::new();
    for anchor in op.anchors() {
        let source = anchor.file();
        let module = module_home::module_name(source)?;
        members.push(module_home::module_home(workspace, source, &module)?);
    }
    let to = op.to.as_deref().ok_or_else(|| {
        malformed("`move_cluster_to_crate` needs `to`: the destination crate's directory")
    })?;

    Ok(MovingCluster {
        members,
        destination: new_crate::destination_of(workspace, op, to)?,
        reexport: op.reexport.unwrap_or(Reexport::None),
        creates: NewCrate::named_by(op),
    })
}

/// Resolve a whole cluster into one edit, applied all or not at all.
///
/// Every member's callers are surveyed against the **post-move** shape of the set, so a reference to
/// a co-moving sibling is re-pointed at the destination rather than at the crate it left. The
/// returned edit is the union: there is no ordering in which the tree is half-moved.
///
/// Each member contributes what [`resolve`](super::resolve) describes for one module — a rename, its
/// own re-pointed header, the declaration it leaves behind and the one it gains. The three edits
/// that belong to the *set* rather than to a member are made once over the union: the destination's
/// manifest gains every crate the whole set names, each crate that goes on naming any member gains
/// a dependency on the destination, and the workspace `members` list gains the destination at most
/// once. Computing them per member would write a dependency line, and a members entry, once each.
///
/// # Errors
///
/// Refuses for every reason a single move does, plus: an empty set, a member named twice, and a set
/// whose members do not all leave the same crate — `crate::<module>` is written relative to one
/// crate root, so a set spanning two of them has no single co-moving vocabulary to be read in.
pub fn resolve_cluster(
    engine: &mut dyn ModuleReferences,
    workspace: &Workspace<'_>,
    cluster: &MovingCluster,
) -> Result<WorkspaceEdit> {
    resolved_cluster(engine, workspace, cluster).map(|(edit, _)| edit)
}

/// [`resolve_cluster`]'s edit, and the report of every visibility it widens.
///
/// # Errors
///
/// Refuses for every reason [`resolve_cluster`] does.
pub(crate) fn resolved_cluster(
    engine: &mut dyn ModuleReferences,
    workspace: &Workspace<'_>,
    cluster: &MovingCluster,
) -> Result<(WorkspaceEdit, Vec<VisibilityChange>)> {
    let (edit, report, interfaces) = match &cluster.creates {
        None => widened_cluster(engine, workspace, cluster),
        Some(creation) => creating(engine, workspace, cluster, creation),
    }?;
    // A Bazel workspace's build files say what each crate depends on, as its manifest does.
    let edit = super::bazel_deps::declared(workspace, edit, &interfaces)?;
    Ok((edit, report))
}

/// [`resolve_cluster`] for a set that moves into a crate it creates: the creation is refused where
/// the tree forbids it, the set is resolved against a workspace that already holds the new crate's
/// skeleton — so every edit to its manifest and root reads text that exists — and the edits to the
/// created files are folded into the skeleton, one creation and one change per file.
fn creating(
    engine: &mut dyn ModuleReferences,
    workspace: &Workspace<'_>,
    cluster: &MovingCluster,
    creation: &NewCrate,
) -> Result<(WorkspaceEdit, Vec<VisibilityChange>, CarriedInterfaces)> {
    let first = cluster
        .members
        .first()
        .ok_or_else(|| malformed("a moving cluster names no modules — there is nothing to move"))?;
    let origin = destination::Destination::read_in(workspace, &first.crate_dir)?;
    if let Some(refusal) = creation.refusal(workspace, &origin)? {
        return Err(malformed(refusal));
    }

    let skeleton = creation.skeleton(workspace, &origin)?;
    let mut overlay = workspace.overlay.clone();
    overlay.record(workspace.fs, workspace.root, &skeleton.seeding())?;
    let seeded = Workspace {
        root: workspace.root,
        overlay: &overlay,
        fs: workspace.fs,
    };
    // The new root declares nothing yet, so every member lands in the same gap and would keep the
    // order the plan named them in; by name is the order a sorted root has.
    let mut by_name = cluster.clone();
    by_name
        .members
        .sort_by(|left, right| left.path.cmp(&right.path));
    let (edit, report, interfaces) = widened_cluster(engine, &seeded, &by_name)?;
    let folded = WorkspaceEdit {
        changes: new_crate::folded(&skeleton, edit.changes)?,
    };
    Ok((folded, report, interfaces))
}

/// [`resolve_cluster`]'s edit with the visibilities the move has to widen written into it, and the
/// report of them: every declaration of a moving file that something staying outside still reaches
/// becomes `pub`, because nothing narrower reaches across a crate boundary. Beside it, the interfaces
/// the destination's build file has to list, which the edit does not do yet.
///
/// # Errors
///
/// Refuses for every reason [`resolve_cluster`] does, and for a reached declaration whose
/// visibility cannot be edited in place.
pub(crate) fn widened_cluster(
    engine: &mut dyn ModuleReferences,
    workspace: &Workspace<'_>,
    cluster: &MovingCluster,
) -> Result<(WorkspaceEdit, Vec<VisibilityChange>, CarriedInterfaces)> {
    let (edit, surveys, interfaces) = cluster_edits(engine, workspace, cluster)?;
    let (edit, report) = super::widening::widened(workspace, cluster, edit, &surveys)?;
    Ok((edit, report, interfaces))
}

/// The edit of a whole cluster before any visibility is widened, each member's survey, and the
/// interfaces it carries.
fn cluster_edits(
    engine: &mut dyn ModuleReferences,
    workspace: &Workspace<'_>,
    cluster: &MovingCluster,
) -> Result<(WorkspaceEdit, Vec<super::Survey>, CarriedInterfaces)> {
    let members = read_members(workspace, cluster)?;
    let mut the_set = carried::TheSet::of(workspace, &members)?;
    let following = test_modules::following_of(engine, workspace, &members)?;
    the_set.travelling =
        test_modules::travelling(&members, &the_set.carried.concat(), &following.following);
    let (follow_edits, follow_dev_crates) = test_modules::follow_changes(
        workspace,
        &members,
        &following.following,
        &the_set.co_moving,
    )?;

    let mut gathering = gathering::Gathering {
        the_set: &the_set,
        merged: MergedChanges::default(),
        totals: carried::SetTotals::default(),
        gated: test_modules::test_gated(workspace, &the_set.carried.concat())?,
    };
    for (member, files) in members.iter().zip(&the_set.carried) {
        gathering.member_changes(engine, workspace, member, files)?;
    }
    let gathering::Gathering {
        mut merged,
        totals:
            carried::SetTotals {
                surveys,
                carried: children,
                callers,
                crates_named,
                mut dev_crates_named,
                keeps_naming_it,
            },
        ..
    } = gathering;

    // Every member's callers are written together: two members named in one `use` group of a
    // caller are one edit of that statement, not two over spans of the same group.
    absorb_after_the_loop(
        workspace,
        cluster,
        &members,
        follow_edits,
        &mut merged,
        &surveys,
        callers,
    )?;
    dev_crates_named.extend(follow_dev_crates);

    // Read off the first member because every member shares them: `read_members` refuses a set
    // whose members leave different crates, and the destination is the set's own field.
    let interfaces = absorb_across_the_set(
        workspace,
        members,
        &mut merged,
        crates_named,
        dev_crates_named,
        keeps_naming_it,
    )?;

    Ok((
        WorkspaceEdit {
            changes: merged.changes(),
        },
        surveys.into_iter().chain(children).collect(),
        interfaces,
    ))
}

/// What follows the per-member loop: the callers' rewrites (unless the set is re-exported), what each member
/// leaves behind, what the destination declares, and the follow edits.
fn absorb_after_the_loop(
    workspace: &Workspace<'_>,
    cluster: &MovingCluster,
    members: &[super::Move],
    follow_edits: Vec<FileEdit>,
    merged: &mut MergedChanges,
    surveys: &[super::Survey],
    callers: Vec<super::PlannedRewrite>,
) -> Result<()> {
    if cluster.reexport == Reexport::None {
        merged.absorb_all(callers::caller_changes(workspace, callers)?);
    }
    merged.absorb_all(moving::left_behind(workspace, members, surveys)?);
    merged.absorb_all(moving::declared_in_destination(workspace, members)?);
    merged.absorb_all(follow_edits);
    Ok(())
}

/// The edits every member of the set shares: the destination's manifest, its dependents, and the workspace
/// members list. Answers the interfaces the set carries, which are in no manifest.
fn absorb_across_the_set(
    workspace: &Workspace<'_>,
    members: Vec<super::Move>,
    merged: &mut MergedChanges,
    crates_named: BTreeSet<String>,
    mut dev_crates_named: BTreeSet<String>,
    keeps_naming_it: Dependents,
) -> Result<CarriedInterfaces> {
    let across_the_set = &members[0];
    dev_crates_named.retain(|named| !crates_named.contains(named));
    if across_the_set.destination.is_an_interface() {
        let naming = Naming {
            crates: crates_named,
            dev_crates: dev_crates_named,
            dependents: keeps_naming_it,
        };
        merged.absorb_all(interface_destination::declared(
            workspace,
            across_the_set,
            naming,
        )?);
        return Ok(CarriedInterfaces::default());
    }
    let mut crossing = Crossing::between(
        workspace,
        &across_the_set.origin,
        &across_the_set.destination,
    )?;
    let crates_named = crossing.left_to_manifests(workspace, crates_named, false)?;
    let dev_crates_named = crossing.left_to_manifests(workspace, dev_crates_named, true)?;
    merged.absorb(across_the_set.destination_manifest(
        workspace,
        &crates_named,
        &dev_crates_named,
    )?);
    merged.absorb_all(across_the_set.dependents_on_the_destination(workspace, &keeps_naming_it)?);
    merged.absorb_all(across_the_set.workspace_members(workspace)?);
    let naming_it = keeps_naming_it.that_are_interfaces();
    let named_by_interfaces = naming_it.map(|(dir, named_in)| (dir.clone(), named_in));
    Ok(CarriedInterfaces {
        named_by_interfaces: named_by_interfaces.collect(),
        ..crossing.carried()
    })
}

/// Every member as the move it is, refusing a set that cannot be resolved as one.
fn read_members(workspace: &Workspace<'_>, cluster: &MovingCluster) -> Result<Vec<moving::Move>> {
    let Some(first) = cluster.members.first() else {
        return Err(malformed(
            "a moving cluster names no modules — there is nothing to move",
        ));
    };
    if cluster.co_moving().len() != cluster.members.len() {
        return Err(malformed(
            "a moving cluster names the same module twice — it would be moved, declared and \
             depended on twice over",
        ));
    }

    let mut members = Vec::new();
    for home in &carried::fold_carried_members(cluster.members.clone()) {
        if home.crate_dir != first.crate_dir {
            return Err(malformed(format!(
                "`{}` and `{}` are in different crates, so the set has no one crate root for its \
                 `crate::` paths to be read against — move one crate's modules at a time",
                first.crate_dir, home.crate_dir
            )));
        }
        members.push(moving::Move::of(
            workspace,
            home,
            &cluster.destination,
            cluster.reexport,
        )?);
    }
    Ok(members)
}

/// The edits a cluster makes, with each file changed exactly once.
///
/// Every member addresses its edits in the coordinates of the tree as it stands, so the whole set
/// shares one coordinate space per file — and [`crate::apply::edited`] folds one file's edits
/// last-first within that space. Two `FileEdit::Change`s for one path would instead be applied in
/// sequence, the second against text the first had already shifted.
#[derive(Default)]
struct MergedChanges {
    /// The paths in the order they were first changed, which is the order they are reported in.
    order: Vec<String>,
    edits: BTreeMap<String, Vec<TextEdit>>,
    /// Renames and creations, which carry no text to merge.
    resources: Vec<FileEdit>,
}

impl MergedChanges {
    fn add(&mut self, path: String, edits: Vec<TextEdit>) {
        if !self.edits.contains_key(&path) {
            self.order.push(path.clone());
        }
        self.edits.entry(path).or_default().extend(edits);
    }

    fn absorb_all(&mut self, changes: Vec<FileEdit>) {
        for change in changes {
            self.absorb(change);
        }
    }

    fn absorb(&mut self, change: FileEdit) {
        match change {
            FileEdit::Change { path, edits } => self.add(path, edits),
            resource => self.resources.push(resource),
        }
    }

    /// The resource operations, then one change per file.
    ///
    /// A change with no edits names a file the operation did not touch, and the journal would hash
    /// it as one it did.
    fn changes(mut self) -> Vec<FileEdit> {
        let mut changes = self.resources;
        for path in self.order {
            let edits = self.edits.remove(&path).unwrap_or_default();
            if !edits.is_empty() {
                changes.push(FileEdit::Change { path, edits });
            }
        }
        changes
    }
}

mod gathering;
mod stranded;
use crate::crate_move::moving::callers;
pub use stranded::siblings_left_behind;
pub(crate) use stranded::{rust_files_under, stranded_siblings};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::crate_move::{manifest_edits, DeclarationKind, ItemReferences, Reference};
    use crate::plan::{Anchor, RefactorKind};

    const ORIGIN: &str = "crates/origin";
    const ORIGIN_ROOT: &str = "crates/origin/src/lib.rs";
    const SPAWNER: &str = "crates/origin/src/spawner.rs";
    const WORKER: &str = "crates/origin/src/spawn_worker.rs";
    const DESTINATION: &str = "crates/destination";
    const DESTINATION_ROOT: &str = "crates/destination/src/lib.rs";
    const DESTINATION_MANIFEST: &str = "crates/destination/Cargo.toml";

    /// A crate whose two modules name each other, the crate they are going to, and a workspace
    /// root that lists neither.
    ///
    /// Every file is real because everything the operation decides, it reads: the declared package
    /// names, the `mod` lines it replaces, the headers it re-points and both manifests. The pair
    /// referencing each other is the shape that defeated `#unbundle` node 3.
    struct AWorkspace {
        root: tempfile::TempDir,
        overlay: crate::Overlay,
    }

    fn a_workspace_with_an_entangled_pair() -> AWorkspace {
        AWorkspace {
            root: tempfile::tempdir().expect("a temporary directory"),
            overlay: crate::Overlay::default(),
        }
        .with(
            "Cargo.toml",
            "[workspace]\nmembers = [\n    \"crates/origin\",\n]\n",
        )
        .with(
            "crates/origin/Cargo.toml",
            "[package]\nname = \"origin\"\n\n[dependencies]\nshared = { path = \"../shared\" }\n",
        )
        .with(
            ORIGIN_ROOT,
            "//! The origin.\n\nmod spawner;\nmod spawn_worker;\nmod runtime;\n",
        )
        .with(
            SPAWNER,
            "use crate::spawn_worker::Worker;\n\npub struct Spawner;\n",
        )
        .with(
            WORKER,
            "use crate::spawner::Spawner;\n\npub struct Worker;\n",
        )
        .with("crates/origin/src/runtime.rs", "pub struct Clock;\n")
        .with(
            "crates/destination/Cargo.toml",
            "[package]\nname = \"destination\"\n\n[dependencies]\n",
        )
        .with(DESTINATION_ROOT, "//! The destination.\n\n")
    }

    impl AWorkspace {
        fn with(self, path: &str, text: &str) -> Self {
            let absolute = self.root.path().join(path);
            std::fs::create_dir_all(absolute.parent().expect("a parent")).expect("directories");
            std::fs::write(absolute, text).expect("the file is written");
            self
        }

        fn read(&self, path: &str) -> String {
            std::fs::read_to_string(self.root.path().join(path)).expect("the file is read")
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
    /// A fake rather than a mock: it answers the one question the engine answers — which places
    /// outside a module's own file name each of its items — and the deciding half under test cannot
    /// tell it from the Rust backend's own implementation.
    #[derive(Default)]
    struct AKnownReferenceSet {
        by_module: BTreeMap<String, Vec<ItemReferences>>,
    }

    fn nothing_reaches_the_set() -> AKnownReferenceSet {
        AKnownReferenceSet::default()
    }

    impl AKnownReferenceSet {
        /// Every place each of `referring` names `item`, which `module` declares — the import that
        /// binds the name and each use of it, as the server reports them.
        fn reaching(
            mut self,
            item: &str,
            in_module: &str,
            from: &[&str],
            workspace: &AWorkspace,
        ) -> Self {
            let referenced_at = from
                .iter()
                .flat_map(|file| {
                    let text = workspace.read(file);
                    text.match_indices(item)
                        .map(|(offset, _)| Reference {
                            path: (*file).to_string(),
                            at: manifest_edits::position_of(&text, offset),
                        })
                        .collect::<Vec<_>>()
                })
                .collect();

            let declaration = workspace.read(in_module);
            let declared_at = manifest_edits::position_of(
                &declaration,
                declaration
                    .find(item)
                    .expect("the module declares the item"),
            );
            self.by_module
                .entry(in_module.to_string())
                .or_default()
                .push(ItemReferences {
                    item: item.to_string(),
                    referenced_at,
                    declared_at,
                    within: Vec::new(),
                    kind: DeclarationKind::Item,
                });
            self
        }
    }

    impl ModuleReferences for AKnownReferenceSet {
        fn outside_references(
            &mut self,
            _workspace: &Workspace<'_>,
            file: &str,
        ) -> Result<Vec<ItemReferences>> {
            Ok(self.by_module.get(file).cloned().unwrap_or_default())
        }
    }

    fn a_member(module: &str) -> module_home::ModuleHome {
        module_home::ModuleHome {
            crate_dir: ORIGIN.to_string(),
            declared_in: ORIGIN_ROOT.to_string(),
            path: vec![module.to_string()],
        }
    }

    fn a_cluster_of(members: &[&str], reexport: Reexport) -> MovingCluster {
        MovingCluster {
            members: members.iter().map(|module| a_member(module)).collect(),
            destination: destination::Destination {
                dir: DESTINATION.to_string(),
                package: "destination".to_string(),
                extern_name: "destination".to_string(),
                kind: destination::DestinationKind::Crate,
            },
            reexport,
            creates: None,
        }
    }

    /// What a file reads as once the cluster's edits for it are applied — its own text where the
    /// cluster authored none.
    ///
    /// Authoring nothing is a real outcome, not an absent one: a path that already says what it
    /// has to say after the move is left alone, and an identity edit would make the journal hash a
    /// file the operation did not touch. The assertion the caller makes is on the text either way.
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
            .unwrap_or_default();

        crate::apply::edited(workspace.read(path), &edits).expect("the edits apply")
    }

    fn renames(edit: &WorkspaceEdit) -> Vec<(&str, &str)> {
        edit.changes
            .iter()
            .filter_map(|change| match change {
                FileEdit::Rename { from, to } => Some((from.as_str(), to.as_str())),
                _ => None,
            })
            .collect()
    }

    fn changed(edit: &WorkspaceEdit) -> Vec<&str> {
        edit.changes
            .iter()
            .filter_map(|change| match change {
                FileEdit::Change { path, .. } => Some(path.as_str()),
                _ => None,
            })
            .collect()
    }

    /// AC1 — the whole set moves in one edit, so the tree is never left half-moved.
    #[test]
    fn moves_every_member_of_a_mutually_referencing_set_in_one_edit() {
        // Given a pair of modules that name each other, moving together
        let workspace = a_workspace_with_an_entangled_pair();
        let mut engine = nothing_reaches_the_set();
        let cluster = a_cluster_of(&["spawner", "spawn_worker"], Reexport::Glob);

        // When the set is resolved
        let edit = resolve_cluster(&mut engine, &workspace.workspace(), &cluster)
            .expect("a cluster resolves");

        // Then both files move, in the one edit
        assert_eq!(
            renames(&edit),
            vec![
                (SPAWNER, "crates/destination/src/spawner.rs"),
                (WORKER, "crates/destination/src/spawn_worker.rs"),
            ]
        );
    }

    /// AC2 — a path reaching a sibling that is coming along resolves in the destination, because by
    /// the time the edit lands that sibling is there.
    ///
    /// Which is `crate::`, not the destination's package name: the destination *is* `crate` for a
    /// file that has arrived in it, and `use destination::…` written inside crate `destination` is
    /// `E0433`. The live suite settles that with `cargo check`; this pins the text it produces.
    #[test]
    fn points_a_path_reaching_a_co_moving_sibling_at_the_destination() {
        // Given a member whose header names a sibling in the same set
        let workspace = a_workspace_with_an_entangled_pair();
        let mut engine = nothing_reaches_the_set();
        let cluster = a_cluster_of(&["spawner", "spawn_worker"], Reexport::Glob);

        // When
        let edit = resolve_cluster(&mut engine, &workspace.workspace(), &cluster)
            .expect("a cluster resolves");

        // Then
        assert_eq!(
            applied(&edit, SPAWNER, &workspace),
            "use crate::spawn_worker::Worker;\n\npub struct Spawner;\n"
        );
    }

    /// AC3 — a path reaching a module staying behind names the origin, exactly as a single-module
    /// move leaves it.
    #[test]
    fn points_a_path_reaching_a_module_staying_behind_at_the_origin() {
        // Given a member whose header names a module the set does not include
        let workspace = a_workspace_with_an_entangled_pair().with(
            SPAWNER,
            "use crate::runtime::Clock;\nuse crate::spawn_worker::Worker;\n\npub struct Spawner;\n",
        );
        let mut engine = nothing_reaches_the_set();
        let cluster = a_cluster_of(&["spawner", "spawn_worker"], Reexport::None);

        // When
        let edit = resolve_cluster(&mut engine, &workspace.workspace(), &cluster)
            .expect("a cluster with no facade resolves");

        // Then only the path reaching a module staying behind was sent to the origin
        assert_eq!(
            applied(&edit, SPAWNER, &workspace),
            "use origin::runtime::Clock;\nuse crate::spawn_worker::Worker;\n\n\
             pub struct Spawner;\n"
        );
    }

    /// AC4 — a co-moving reference is not an outbound dependency, so the destination is never made
    /// to depend on itself. Cargo's own error for that names neither the module nor the operation.
    #[test]
    fn does_not_make_the_destination_depend_on_itself() {
        // Given a set whose every `crate::` path reaches another member
        let workspace = a_workspace_with_an_entangled_pair();
        let mut engine = nothing_reaches_the_set();
        let cluster = a_cluster_of(&["spawner", "spawn_worker"], Reexport::Glob);

        // When
        let edit = resolve_cluster(&mut engine, &workspace.workspace(), &cluster)
            .expect("a cluster resolves");

        // Then the destination's manifest gained nothing at all
        assert!(
            !changed(&edit).contains(&DESTINATION_MANIFEST),
            "the destination's manifest was edited for a set that names no other crate: {:?}",
            changed(&edit)
        );
    }

    /// AC1 — the destination declares every member, so the set arrives whole.
    #[test]
    fn declares_every_member_in_the_crate_they_arrive_in() {
        // Given
        let workspace = a_workspace_with_an_entangled_pair();
        let mut engine = nothing_reaches_the_set();
        let cluster = a_cluster_of(&["spawner", "spawn_worker"], Reexport::Glob);

        // When
        let edit = resolve_cluster(&mut engine, &workspace.workspace(), &cluster)
            .expect("a cluster resolves");

        // Then
        assert_eq!(
            applied(&edit, DESTINATION_ROOT, &workspace),
            "//! The destination.\n\npub mod spawner;\npub mod spawn_worker;\n"
        );
    }

    /// The workspace `members` list gains the destination **once**, however many modules moved:
    /// a list with the same crate in it twice is a manifest cargo refuses to read.
    #[test]
    fn adds_the_destination_to_the_workspace_members_once_for_the_whole_set() {
        // Given a set of two moving into a crate the workspace does not list
        let workspace = a_workspace_with_an_entangled_pair();
        let mut engine = nothing_reaches_the_set();
        let cluster = a_cluster_of(&["spawner", "spawn_worker"], Reexport::Glob);

        // When
        let edit = resolve_cluster(&mut engine, &workspace.workspace(), &cluster)
            .expect("a cluster resolves");

        // Then
        assert_eq!(
            applied(&edit, "Cargo.toml", &workspace),
            "[workspace]\nmembers = [\n    \"crates/origin\",\n    \"crates/destination\",\n]\n"
        );
    }

    /// A caller outside the set is re-pointed once, from the file it sits in — and a reference
    /// inside the set is left to the member's own header pass, which is already moving it.
    #[test]
    fn re_points_a_caller_outside_the_set_without_touching_one_inside_it() {
        // Given a module staying behind that names a member, and members that name each other
        let workspace = a_workspace_with_an_entangled_pair().with(
            "crates/origin/src/runtime.rs",
            "use crate::spawner::Spawner;\n\npub fn boot(spawner: &Spawner) {}\n",
        );
        let mut engine = nothing_reaches_the_set()
            .reaching(
                "Spawner",
                SPAWNER,
                &["crates/origin/src/runtime.rs", WORKER],
                &workspace,
            )
            .reaching("Worker", WORKER, &[SPAWNER], &workspace);
        let cluster = a_cluster_of(&["spawner", "spawn_worker"], Reexport::None);

        // When
        let edit = resolve_cluster(&mut engine, &workspace.workspace(), &cluster)
            .expect("a cluster with no facade resolves");

        // Then the module outside the set names the destination, and the member's own header was
        // left to say `crate::` — re-pointing it here as well would author two edits over one span
        assert_eq!(
            applied(&edit, "crates/origin/src/runtime.rs", &workspace),
            "use destination::spawner::Spawner;\n\npub fn boot(spawner: &Spawner) {}\n"
        );
        assert_eq!(
            applied(&edit, WORKER, &workspace),
            "use crate::spawner::Spawner;\n\npub struct Worker;\n"
        );
    }

    /// `crate::<module>` is written against one crate root, so a set spanning two crates has no
    /// single vocabulary to read its co-moving paths in.
    #[test]
    fn refuses_a_set_whose_members_leave_different_crates() {
        // Given a set naming a module in another crate
        let workspace = a_workspace_with_an_entangled_pair();
        let mut engine = nothing_reaches_the_set();
        let mut cluster = a_cluster_of(&["spawner"], Reexport::Glob);
        cluster.members.push(module_home::ModuleHome {
            crate_dir: "crates/elsewhere".to_string(),
            declared_in: "crates/elsewhere/src/lib.rs".to_string(),
            path: vec!["spawn_worker".to_string()],
        });

        // When
        let outcome = resolve_cluster(&mut engine, &workspace.workspace(), &cluster);

        // Then
        assert_refusal(outcome).naming("different crates");
    }

    /// A member named twice would be moved, declared and depended on twice over.
    #[test]
    fn refuses_a_set_naming_the_same_module_twice() {
        // Given
        let workspace = a_workspace_with_an_entangled_pair();
        let mut engine = nothing_reaches_the_set();
        let cluster = a_cluster_of(&["spawner", "spawner"], Reexport::Glob);

        // When
        let outcome = resolve_cluster(&mut engine, &workspace.workspace(), &cluster);

        // Then
        assert_refusal(outcome).naming("same module twice");
    }

    /// An empty set is a plan defect rather than a move of nothing: every edit the operation makes
    /// beyond a member's own is read off the set, and there would be nothing to read.
    #[test]
    fn refuses_a_set_with_no_members() {
        // Given
        let workspace = a_workspace_with_an_entangled_pair();
        let mut engine = nothing_reaches_the_set();
        let cluster = a_cluster_of(&[], Reexport::Glob);

        // When
        let outcome = resolve_cluster(&mut engine, &workspace.workspace(), &cluster);

        // Then
        assert_refusal(outcome).naming("no modules");
    }

    /// The scan reads paths, not substrings: `spawner_pool` is a module of its own, and reporting
    /// it as a reference to `spawner` is the kind of finding that teaches a reader to skip them.
    #[test]
    fn does_not_read_a_longer_module_name_as_a_reference() {
        // Given text naming a module whose name begins with the moving one's
        let text = "use crate::spawner_pool::Pool;\n";

        // When
        let names =
            stranded::names_the_module(text, &["spawner".to_string()], &["other".to_string()]);

        // Then
        assert!(
            !names,
            "`spawner_pool` was read as a reference to `spawner`"
        );
    }

    /// A `super::` path is read against the module holding the file, so a nested sibling's
    /// reference is attributed to the module it actually reaches.
    #[test]
    fn reads_a_super_path_against_the_module_holding_the_file() {
        // Given a file in `supervisor/`, naming its own sibling
        let text = "use super::spawner::Spawner;\n";

        // When it is read for a reference to `supervisor::spawner`, and to the crate-root one
        let nested = stranded::names_the_module(
            text,
            &["supervisor".to_string(), "spawner".to_string()],
            &["supervisor".to_string(), "client".to_string()],
        );
        let at_the_root = stranded::names_the_module(
            text,
            &["spawner".to_string()],
            &["supervisor".to_string(), "client".to_string()],
        );

        // Then
        assert!(
            nested,
            "`super::spawner` did not reach `supervisor::spawner`"
        );
        assert!(
            !at_the_root,
            "`super::spawner` was read as reaching the crate-root `spawner`"
        );
    }

    /// AC7 — the finding names the operation it is about, so a reader can fix the plan by index.
    #[test]
    fn ties_a_stranded_sibling_to_the_operation_that_would_strand_it() {
        // Given a plan whose second operation moves half of a mutually-referencing pair
        let workspace = a_workspace_with_an_entangled_pair();
        let plan = [a_move_of("runtime"), a_move_of("spawner")];

        // When
        let findings = stranded::stranded_siblings(&workspace.workspace(), &plan)
            .expect("the check reads the workspace");

        // Then
        assert_eq!(
            findings.iter().map(|(op, _)| *op).collect::<Vec<_>>(),
            vec![1],
            "the findings are not the second operation's: {findings:?}"
        );
    }

    /// A module staying behind that names the one moving is what a facade serves: the path it
    /// writes, `crate::spawner::…`, resolves through `pub use destination::spawner::*;` exactly as
    /// before. Flagging it made every move of a module anything still calls look like a defect.
    #[test]
    fn does_not_report_a_module_staying_behind_that_names_one_leaving_behind_a_facade() {
        // Given a module that names nothing staying, called by two modules that are staying
        let workspace = a_workspace_with_an_entangled_pair()
            .with(SPAWNER, "pub struct Spawner;\n")
            .with(
                "crates/origin/src/runtime.rs",
                "use crate::spawner::Spawner;\n\npub fn boot(spawner: &Spawner) {}\n",
            );
        let plan = [a_move_of("spawner")];

        // When
        let findings = stranded::stranded_siblings(&workspace.workspace(), &plan)
            .expect("the check reads the workspace");

        // Then
        assert_eq!(findings, Vec::<(usize, String)>::new());
    }

    /// The protection the finding exists for: a moved module naming a sibling that stays behind
    /// makes the destination depend on the crate it left, while the facade keeps that crate naming
    /// the destination — a cycle `apply` refuses.
    #[test]
    fn reports_a_moving_module_that_names_a_sibling_staying_behind_a_facade() {
        // Given a module that names a sibling the plan does not move
        let workspace = a_workspace_with_an_entangled_pair().with(WORKER, "pub struct Worker;\n");
        let plan = [a_move_of("spawner")];

        // When
        let findings = stranded::stranded_siblings(&workspace.workspace(), &plan)
            .expect("the check reads the workspace");

        // Then
        assert_findings(findings)
            .are_about_operations(&[0])
            .naming("origin::spawn_worker::Worker");
    }

    /// With no facade, `apply` re-points every caller it finds at the destination, so a module
    /// staying behind that names the one leaving is rewritten rather than broken.
    #[test]
    fn does_not_report_a_module_staying_behind_that_names_one_leaving_without_a_facade() {
        // Given a module that names nothing staying, called by a module that is staying
        let workspace = a_workspace_with_an_entangled_pair().with(SPAWNER, "pub struct Spawner;\n");
        let plan = [a_move_without_a_facade_of("spawner")];

        // When
        let findings = stranded::stranded_siblings(&workspace.workspace(), &plan)
            .expect("the check reads the workspace");

        // Then
        assert_eq!(findings, Vec::<(usize, String)>::new());
    }

    /// Without a facade the crate left behind still names the destination wherever a caller of the
    /// moved module is re-pointed — so a moved module naming that crate back is the same cycle.
    #[test]
    fn reports_a_mutually_referencing_pair_split_by_a_move_without_a_facade() {
        // Given a pair that name each other, one of which moves
        let workspace = a_workspace_with_an_entangled_pair();
        let plan = [a_move_without_a_facade_of("spawner")];

        // When
        let findings = stranded::stranded_siblings(&workspace.workspace(), &plan)
            .expect("the check reads the workspace");

        // Then
        assert_findings(findings)
            .are_about_operations(&[0])
            .naming("origin::spawn_worker::Worker")
            .naming(WORKER);
    }

    /// Without a facade and with nothing left behind naming it, the moved module depending on the
    /// crate it left is one edge, not a cycle — `points_a_path_reaching_a_module_staying_behind_at_the_origin`
    /// is `apply` resolving exactly that move.
    #[test]
    fn does_not_report_a_module_leaving_without_a_facade_that_nothing_left_behind_names() {
        // Given a module naming a sibling staying behind, which nothing staying names back
        let workspace = a_workspace_with_an_entangled_pair()
            .with(
                SPAWNER,
                "use crate::runtime::Clock;\n\npub struct Spawner;\n",
            )
            .with(WORKER, "pub struct Worker;\n");
        let plan = [a_move_without_a_facade_of("spawner")];

        // When
        let findings = stranded::stranded_siblings(&workspace.workspace(), &plan)
            .expect("the check reads the workspace");

        // Then
        assert_eq!(findings, Vec::<(usize, String)>::new());
    }

    fn a_move_without_a_facade_of(module: &str) -> RefactorOp {
        RefactorOp {
            reexport: Some(Reexport::None),
            ..a_move_of(module)
        }
    }

    /// What a check found, read as the plan's reader reads it: by operation, then by what it says.
    struct TheFindings(Vec<(usize, String)>);

    fn assert_findings(findings: Vec<(usize, String)>) -> TheFindings {
        TheFindings(findings)
    }

    impl TheFindings {
        fn are_about_operations(self, expected: &[usize]) -> Self {
            assert_eq!(
                self.0.iter().map(|(op, _)| *op).collect::<Vec<_>>(),
                expected,
                "the findings are not about the expected operations: {:?}",
                self.0
            );
            self
        }

        fn naming(self, fragment: &str) -> Self {
            assert!(
                self.0.iter().all(|(_, said)| said.contains(fragment)),
                "expected every finding to name `{fragment}`: {:?}",
                self.0
            );
            self
        }
    }

    fn a_move_of(module: &str) -> RefactorOp {
        RefactorOp {
            id: None,
            op: RefactorKind::MoveModuleToCrate,
            anchor: Anchor::Symbol {
                file: format!("{ORIGIN}/src/{module}.rs"),
                path: module.to_string(),
            },
            name: None,
            to: Some(DESTINATION.to_string()),
            variant: None,
            with_private_deps: false,
            reexport: Some(Reexport::Glob),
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

    /// A refusal is only useful if it names what made it refuse.
    struct ARefusal(crate::RestructureError);

    fn assert_refusal<T: std::fmt::Debug>(outcome: Result<T>) -> ARefusal {
        match outcome {
            Err(error) => ARefusal(error),
            Ok(value) => panic!("expected a refusal but the cluster resolved: {value:?}"),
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
