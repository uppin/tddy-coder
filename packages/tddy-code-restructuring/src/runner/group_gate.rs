//! The gate at a transactional group's end, and the rollback when the group does not pass it.
//!
//! Some refactors cannot compile step by step — change a type, then adapt every use — so a plan
//! marks consecutive operations as one group. Ungrouped operations are judged by the end-of-run gate
//! ([`super::refuse_a_broken_result`]); a group is judged at its own end as well, by a compile check
//! of every target of the packages its members touched (with the workspace's own build system,
//! [`crate::RustBuild`]). A group that fails there fails the run, which puts back everything it
//! wrote ([`super::RunUndo`]).
//!
//! A process killed inside a group puts nothing back. For that case the members journal the bytes
//! they overwrite ([`crate::journal::PreImage`]), and a resume that finds a group open
//! ([`Journal::open_group`]) rolls it back from them before it runs anything: contents rewritten,
//! created files removed, renames undone, everything before the group still applied.
//!
//! Both apply loops call these — the command line's ([`super::apply_from_store`]) and the index
//! daemon's.

use std::collections::BTreeSet;
use std::path::Path;

use tokio_util::sync::CancellationToken;

use crate::apply::touched_paths;
use crate::backends::rust::{discard, WAIT_HEARTBEAT};
use crate::journal::{Journal, JournalRecord, OpStatus, PreImage};
use crate::spawn_record::SpawnRecorder;
use crate::{LedgerCheckpoint, OpId, Plan, Resolution, RestructureError, Result};

use super::compile_gate::{failing_check, owning_packages, Checking};
use super::{Options, StatePaths};

/// A group being applied by a run: what an apply loop carries from its first member to its last.
///
/// The loop calls [`GroupRun::begin`] at each operation while it holds none, [`GroupRun::pre_image`]
/// before committing a member, [`GroupRun::applied`] after, and [`GroupRun::finish`] once
/// [`GroupRun::closes_at`] says the member was the last — which gates the group. Members are **not**
/// refreshed into the plan store while the group is open: [`GroupRun::finish`] hands them back so
/// the caller does that at the group's end, once the tree is known to compile.
pub struct GroupRun {
    group: String,
    /// The plan index of the group's last member — where its end gate runs.
    last: usize,
    captured: BTreeSet<String>,
    applied: Vec<(usize, Resolution)>,
}

impl GroupRun {
    /// Begin the group the operation at `index` belongs to, journalling `group_started` naming the
    /// members from `index` on. `None` for an ungrouped operation.
    pub fn begin(
        fs: &dyn tddy_fs_contract::Fs,
        plan: &Plan,
        index: usize,
        paths: &StatePaths,
        journal: &mut Journal,
    ) -> Result<Option<GroupRun>> {
        let Some(group) = plan.ops.get(index).and_then(|op| op.group.clone()) else {
            return Ok(None);
        };
        let members: Vec<usize> = plan
            .ops
            .iter()
            .enumerate()
            .skip(index)
            .take_while(|(_, op)| op.group.as_deref() == Some(group.as_str()))
            .map(|(member, _)| member)
            .collect();
        let last = *members
            .last()
            .expect("a group holds at least the operation that opens it");
        journal.append_on(
            fs,
            &paths.journal,
            JournalRecord::group_started(index, group.clone(), members.clone()),
        )?;
        Ok(Some(GroupRun {
            group,
            last,
            captured: BTreeSet::new(),
            applied: Vec::new(),
        }))
    }

    /// The group's id.
    pub fn name(&self) -> &str {
        &self.group
    }

    /// Journal the bytes of every file member `index`'s edit touches that no earlier member of the
    /// group has — before the member's `in_flight` record, so a crash anywhere inside the group
    /// leaves what a rollback restores from.
    // The member's coordinates, the tree, the state files and the journal — the same
    // handle set `commit_operation` threads.
    #[allow(clippy::too_many_arguments)]
    pub fn pre_image(
        &mut self,
        fs: &dyn tddy_fs_contract::Fs,
        index: usize,
        id: Option<&OpId>,
        resolved: &Resolution,
        root: &Path,
        paths: &StatePaths,
        journal: &mut Journal,
    ) -> Result<()> {
        let mut images = Vec::new();
        for path in touched_paths(&resolved.edit) {
            if self.captured.insert(path.clone()) {
                images.push(PreImage::capture_on(fs, root, &path)?);
            }
        }
        if images.is_empty() {
            return Ok(());
        }
        journal.append_on(
            fs,
            &paths.journal,
            JournalRecord::pre_imaged(index, id.cloned(), self.group.clone(), images),
        )
    }

    /// Keep member `index`'s resolution, for the plan refresh at the group's end.
    pub fn applied(&mut self, index: usize, resolved: Resolution) {
        self.applied.push((index, resolved));
    }

    /// Whether member `index` is the last of the group.
    pub fn closes_at(&self, index: usize) -> bool {
        self.last == index
    }

    /// Judge the group at its end. Passing journals `group_completed` and returns every member's
    /// resolution, in plan order, for the caller to refresh the plan store with.
    ///
    /// # Errors
    ///
    /// [`RestructureError::GroupDoesNotCompile`], any other error the check raised (a manifest that
    /// cannot be read, say), or [`RestructureError::CallerStopped`] when `cancel` fired during it.
    /// The tree is as the members left it: undoing it is the run's ([`super::RunUndo`]).
    pub fn finish(
        self,
        gate: &GroupGate<'_>,
        journal: &mut Journal,
        spawns: &SpawnRecorder,
    ) -> Result<Vec<(usize, Resolution)>> {
        gate_group(gate, &self.group, journal, spawns)?;
        journal.append_on(
            &*gate.options.fs,
            &gate.paths.journal,
            JournalRecord::group_completed(self.last, self.group),
        )?;
        Ok(self.applied)
    }
}

/// What a run needs beside the journal to enter, gate and roll back a group.
pub struct GroupGate<'a> {
    pub root: &'a Path,
    pub paths: &'a StatePaths,
    pub cancel: &'a CancellationToken,
    /// The run's: the filesystem port the group's journalling, pre-images and rollback go through,
    /// and the Bazel a Bazel workspace's group is checked with.
    pub options: &'a Options,
}

/// What committing one operation left for the plan store to refresh.
pub enum Settled {
    /// The operation belongs to a group that is still open: nothing is refreshed yet.
    Pending,
    /// Operations whose edits are final, in plan order: the operation itself when it is ungrouped,
    /// every member once its group has compiled.
    Ready(Vec<(usize, Resolution)>),
}

impl GroupRun {
    /// Before committing operation `index`: begin its group when it opens one and `slot` holds none,
    /// then journal the pre-images the group's open member needs. Does nothing for an ungrouped
    /// operation.
    pub fn enter(
        slot: &mut Option<GroupRun>,
        plan: &Plan,
        index: usize,
        id: Option<&OpId>,
        resolved: &Resolution,
        gate: &GroupGate<'_>,
        journal: &mut Journal,
    ) -> Result<()> {
        if slot.is_none() {
            *slot = GroupRun::begin(&*gate.options.fs, plan, index, gate.paths, journal)?;
        }
        match slot.as_mut() {
            Some(open) => open.pre_image(
                &*gate.options.fs,
                index,
                id,
                resolved,
                gate.root,
                gate.paths,
                journal,
            ),
            None => Ok(()),
        }
    }

    /// After committing operation `index`: keep it for its group, and judge the group when it was
    /// the last member (`on_check` is told the group's name first). An ungrouped operation is
    /// settled at once.
    ///
    /// # Errors
    ///
    /// Those of [`GroupRun::finish`].
    pub fn settle(
        slot: &mut Option<GroupRun>,
        index: usize,
        resolved: Resolution,
        gate: &GroupGate<'_>,
        spawns: &SpawnRecorder,
        journal: &mut Journal,
        on_check: impl FnOnce(&str),
    ) -> Result<Settled> {
        let Some(mut open) = slot.take() else {
            return Ok(Settled::Ready(vec![(index, resolved)]));
        };
        open.applied(index, resolved);
        if !open.closes_at(index) {
            *slot = Some(open);
            return Ok(Settled::Pending);
        }
        on_check(open.name());
        let spawns = spawns.for_group(open.name());
        open.finish(gate, journal, &spawns).map(Settled::Ready)
    }
}

/// Refuse the group `group` when the tree its members left does not compile.
///
/// Checked over the packages owning every file the group's members journalled an edit to.
///
/// # Errors
///
/// [`crate::RestructureError::GroupDoesNotCompile`] naming the group and the compiler's errors.
pub fn gate_group(
    gate: &GroupGate<'_>,
    group: &str,
    journal: &Journal,
    spawns: &SpawnRecorder,
) -> Result<()> {
    let touched: BTreeSet<String> = journal
        .group_records(group)
        .iter()
        .filter(|record| record.status == OpStatus::Completed)
        .filter_map(|record| record.edit.as_ref())
        .flat_map(touched_paths)
        .collect();
    let packages = owning_packages(&*gate.options.fs, gate.root, touched.into_iter())?;
    // The group gate has no progress sink in scope: it is reached from the apply loop through
    // `GroupRun::finish`, which carries only the root, the paths and the token. Its check is
    // therefore run silently.
    // TODO(apply-heartbeat): carry the run's sink and cadence into `GroupGate` so a group's check
    // that blocks is narrated like the baseline's.
    let silent = discard();
    let checking = Checking {
        root: gate.root,
        fs: &*gate.options.fs,
        bazel: &gate.options.bazel,
        spawns,
        cancel: gate.cancel,
        progress: &silent,
        wait_heartbeat: WAIT_HEARTBEAT,
    };
    match failing_check(&checking, &packages)? {
        None => Ok(()),
        Some(rejection) => Err(RestructureError::GroupDoesNotCompile {
            group: group.to_string(),
            errors: rejection.errors,
        }),
    }
}

/// Restore every file the group `group` touched from the pre-images its members journalled, then
/// journal `group_rolled_back`.
///
/// Pre-images are restored in reverse of the order they were written, so a file a later member
/// touched first is restored from what the group first saw.
///
/// The ledger checkpoint is put back to the last operation before the group *before* the rollback
/// is journalled: a checkpoint behind the journal is the lag a resume accepts, one ahead of it is a
/// divergence it refuses.
pub fn roll_back_group(
    fs: &dyn tddy_fs_contract::Fs,
    root: &Path,
    group: &str,
    paths: &StatePaths,
    journal: &mut Journal,
) -> Result<()> {
    let records = journal.group_records(group);
    let (Some(started), Some(reached)) = (records.first(), records.last()) else {
        return Err(RestructureError::MalformedPlan(format!(
            "the journal never started the group `{group}`, so there is nothing to roll back"
        )));
    };
    // `group_started` is journalled at the group's first member.
    let first_member = started.op;
    let reached = reached.op;

    for image in journal.group_pre_images(group).iter().rev() {
        image.restore_on(fs, root)?;
    }

    let before_group = journal
        .completed()
        .filter(|record| record.op < first_member)
        .max_by_key(|record| record.op)
        .map(|record| record.op);
    match before_group {
        Some(op) => LedgerCheckpoint {
            op,
            ledger: journal.fold_through(op),
        }
        .write_on(fs, &paths.ledger)?,
        None => match fs.remove_file(&paths.ledger) {
            Ok(()) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(error.into()),
        },
    }

    journal.append_on(
        fs,
        &paths.journal,
        JournalRecord::group_rolled_back(reached, group.to_string()),
    )
}

/// Roll back the group an interrupted run left open, if there is one, so a resume starts from the
/// tree as it was before the group.
///
/// What a run continuing a journal does before it reads a single anchor: the group's end gate must
/// judge members one run applied, so a partial group is undone and applied again whole.
pub fn roll_back_an_open_group(
    fs: &dyn tddy_fs_contract::Fs,
    root: &Path,
    paths: &StatePaths,
    journal: &mut Journal,
    progress: &crate::backends::rust::ProgressSink,
) -> Result<()> {
    let Some(open) = journal.open_group() else {
        return Ok(());
    };
    progress(&format!(
        "group `{}` was interrupted before it finished; rolling it back",
        open.group
    ));
    roll_back_group(fs, root, &open.group, paths, journal)
}
