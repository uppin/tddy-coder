//! An apply is all or nothing: what a run has to remember to leave no trace when it fails.
//!
//! An operation that cannot be resolved, a language server that dies, a caller that goes away, a tree
//! that does not compile at the end — whatever ends a run, the files it wrote go back to what they
//! held when it started. So do the moves and creations it registered with git, its journal and ledger,
//! and every plan it wrote back, so the same plan can be applied again as it was.
//!
//! Both apply loops use it, the command line's ([`super::apply_from_store`]) and the index daemon's:
//! [`RunUndo::begin`] once the run is open, [`RunUndo::before_commit`] ahead of each operation's
//! write, [`RunUndo::before_refresh`] ahead of each write to a plan, and [`RunUndo::settle`] with how
//! the run ended. What ran before it — an earlier run this one continues with `--resume` — is not
//! this run's to undo: a run goes back to where *it* started.
//!
//! What it remembers is in this process's memory. A process killed outright restores nothing; its
//! journal is what the next run resumes from ([`crate::journal::Journal::resume_decision`]).

use std::collections::btree_map::Entry;
use std::collections::BTreeMap;
use std::io::ErrorKind;
use std::panic::{catch_unwind, resume_unwind, AssertUnwindSafe};
use std::path::{Path, PathBuf};

use crate::apply::{git_tracks, remove_emptied_directories, run_git, touched_paths};
use crate::edit::{FileEdit, WorkspaceEdit};
use crate::plan_store::{PlanKey, PlanStore, PlansBefore};
use crate::{RestructureError, Result};

use super::{Options, StatePaths};

/// The lock file of the workspace at the root, which the compile check rewrites when a manifest
/// gained a dependency.
const LOCK_FILE: &str = "Cargo.lock";

/// How a run ended: what it returned, or the panic that ended it.
pub type Ended<T> = std::thread::Result<Result<T>>;

/// Run `run`, holding back a panic so [`RunUndo::settle`] can undo what it wrote first.
pub fn ending<T>(run: impl FnOnce() -> Result<T>) -> Ended<T> {
    // What `run` leaves half changed is exactly what `settle` puts back.
    catch_unwind(AssertUnwindSafe(run))
}

/// Everything a run has changed, as it was before.
#[derive(Debug, Default)]
pub struct RunUndo {
    /// Every file the run touched, relative to the root; `None` for one that did not exist.
    files: BTreeMap<String, Option<Vec<u8>>>,
    /// What the run registered with git, in the order it did.
    registered: Vec<Registered>,
    /// The run's own journal and ledger.
    state: Vec<(PathBuf, Option<Vec<u8>>)>,
    plans: PlansBefore,
}

/// A change `git` was told of, and so has to be told the reverse of.
#[derive(Debug)]
enum Registered {
    Created(String),
    Renamed { from: String, to: String },
}

impl RunUndo {
    /// Remember where the run just opened starts. A dry run changes nothing, so there is nothing to
    /// remember.
    pub fn begin(options: &Options, paths: &StatePaths) -> Result<RunUndo> {
        let mut undo = RunUndo::default();
        if options.dry_run {
            return Ok(undo);
        }
        for path in [&paths.journal, &paths.ledger] {
            // A fresh run has no journal: one found here could only be its own.
            let before = if options.continues_a_journal() {
                bytes_of(&*options.fs, path)?
            } else {
                None
            };
            undo.state.push((path.clone(), before));
        }
        Ok(undo)
    }

    /// Remember every file `edit` touches that the run has not touched yet, and what of it git will
    /// be told.
    pub fn before_commit(
        &mut self,
        options: &Options,
        root: &Path,
        edit: &WorkspaceEdit,
    ) -> Result<()> {
        let fs = &*options.fs;
        for path in touched_paths(edit)
            .into_iter()
            .chain([LOCK_FILE.to_string()])
        {
            if let Entry::Vacant(untouched) = self.files.entry(path) {
                let before = bytes_of(fs, &root.join(untouched.key()))?;
                untouched.insert(before);
            }
        }
        // In the order the edit is applied in: creations first, renames last.
        for change in &edit.changes {
            if let FileEdit::Create { path } = change {
                if !fs.exists(&root.join(path)) {
                    self.registered.push(Registered::Created(path.clone()));
                }
            }
        }
        for change in &edit.changes {
            if let FileEdit::Rename { from, to } = change {
                self.registered.push(Registered::Renamed {
                    from: from.clone(),
                    to: to.clone(),
                });
            }
        }
        Ok(())
    }

    /// Remember every plan `store` holds that the run has not remembered yet, before `running` — the
    /// plan it executes — is refreshed: each held plan is carried through each operation and written
    /// back.
    pub fn before_refresh(&mut self, store: &PlanStore, running: &PlanKey) -> Result<()> {
        store.remember(&mut self.plans, running)
    }

    /// Pass on how the run ended, putting back everything it changed first unless it succeeded.
    ///
    /// `put_back` hands the plans to the store that holds them ([`PlanStore::put_back`]).
    ///
    /// # Errors
    ///
    /// The run's own failure once everything is back; [`RestructureError::NotRestored`], carrying
    /// that failure, when something could not be put back.
    pub fn settle<T>(
        self,
        ended: Ended<T>,
        options: &Options,
        root: &Path,
        put_back: impl FnOnce(PlansBefore) -> Result<()>,
    ) -> Result<T> {
        match ended {
            Ok(Ok(value)) => Ok(value),
            Ok(Err(failure)) => match self.put_everything_back(options, root, put_back) {
                Ok(()) => Err(failure),
                Err(restoring) => Err(RestructureError::NotRestored {
                    failure: failure.to_string(),
                    restoring: restoring.to_string(),
                }),
            },
            Err(panic) => {
                if let Err(restoring) = self.put_everything_back(options, root, put_back) {
                    (options.progress)(&format!(
                        "the run ended in a panic, and what it wrote could not be put back: \
                         {restoring}"
                    ));
                }
                resume_unwind(panic)
            }
        }
    }

    /// Every step is tried even when one fails, so one unwritable file does not leave the rest
    /// changed; the first failure is returned.
    fn put_everything_back(
        self,
        options: &Options,
        root: &Path,
        put_back: impl FnOnce(PlansBefore) -> Result<()>,
    ) -> Result<()> {
        let fs = &*options.fs;
        let wrote = !self.files.is_empty();
        let mut first_failure = None;
        let mut attempt = |step: Result<()>| {
            if let Err(failure) = step {
                first_failure.get_or_insert(failure);
            }
        };
        for registered in self.registered.iter().rev() {
            attempt(registered.unregister(options, root));
        }
        for (path, before) in &self.files {
            attempt(put_file_back(fs, root, path, before.as_deref()));
        }
        for (path, before) in &self.state {
            attempt(write_or_remove(fs, path, before.as_deref()));
        }
        attempt(put_back(self.plans));
        match first_failure {
            Some(failure) => Err(failure),
            None => {
                if wrote {
                    (options.account)(crate::api::RUN_UNDONE);
                }
                Ok(())
            }
        }
    }
}

impl Registered {
    /// Tell git the reverse, so its index is as it was: a file it was told of is forgotten, and a
    /// moved one is moved back with the content it had staged.
    ///
    /// Only what git really was told of is reversed — the operation that failed may have stopped
    /// before this. The files' own bytes are written afterwards, so a path in the way of the move
    /// back is removed and one missing for it is created empty.
    fn unregister(&self, options: &Options, root: &Path) -> Result<()> {
        let (fs, git, spawns) = (&*options.fs, &options.git, &options.spawns);
        match self {
            Registered::Created(path) => run_git(
                git,
                root,
                &["rm", "--cached", "-f", "-q", "--ignore-unmatch", "--", path],
                spawns,
            ),
            Registered::Renamed { from, to } => {
                if !git_tracks(git, root, &[to], spawns)? || git_tracks(git, root, &[from], spawns)?
                {
                    return Ok(());
                }
                write_or_remove(fs, &root.join(from), None)?;
                if let Some(parent) = root.join(from).parent() {
                    fs.create_dir_all(parent)?;
                }
                if !fs.exists(&root.join(to)) {
                    write_or_remove(fs, &root.join(to), Some(b""))?;
                }
                run_git(git, root, &["mv", to, from], spawns)
            }
        }
    }
}

/// The file's bytes, or `None` when it does not exist.
pub(crate) fn bytes_of(fs: &dyn tddy_fs_contract::Fs, path: &Path) -> Result<Option<Vec<u8>>> {
    match fs.read(path) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error.into()),
    }
}

/// Make the file at `path` hold `contents`, or not exist when there are none.
pub(crate) fn write_or_remove(
    fs: &dyn tddy_fs_contract::Fs,
    path: &Path,
    contents: Option<&[u8]>,
) -> Result<()> {
    match contents {
        Some(contents) => {
            if let Some(parent) = path.parent() {
                fs.create_dir_all(parent)?;
            }
            fs.write(path, contents)?;
        }
        None => match fs.remove_file(path) {
            Ok(()) => {}
            Err(error) if error.kind() == ErrorKind::NotFound => {}
            Err(error) => return Err(error.into()),
        },
    }
    Ok(())
}

/// Put one source file back, and remove the directories its removal leaves empty.
fn put_file_back(
    fs: &dyn tddy_fs_contract::Fs,
    root: &Path,
    path: &str,
    before: Option<&[u8]>,
) -> Result<()> {
    write_or_remove(fs, &root.join(path), before)?;
    if before.is_none() {
        remove_emptied_directories(fs, root, [path])?;
    }
    Ok(())
}
