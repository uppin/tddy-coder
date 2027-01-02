//! The held plans as they were before a run changed them, so a failed run can put them back.
//!
//! A run rewrites more than the plan it executes: every other held plan is carried through each of
//! its operations too, and written back. Once the tree is as it was, those anchors describe a tree
//! that no longer exists.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::Instant;

use super::{hash_of, LoadedPlan, OpId, PlanKey, PlanStore, StaleReason};
use crate::runner::{bytes_of, write_or_remove, StatePaths};
use crate::Result;

/// Each plan a run found held, as it was then.
#[derive(Debug, Default)]
pub struct PlansBefore(BTreeMap<PlanKey, PlanBefore>);

#[derive(Debug)]
struct PlanBefore {
    held: LoadedPlan,
    dirty_since: Option<Instant>,
    stale: Option<BTreeMap<OpId, StaleReason>>,
    file: Option<Vec<u8>>,
    /// The plan's own journal, which vouches for its anchors. `None` for the plan being run: that
    /// journal is the run's, and the run puts it back itself.
    journal: Option<(PathBuf, Option<Vec<u8>>)>,
}

impl PlanStore {
    /// Add every held plan `before` does not know yet, as it is now. `running` is the plan a run is
    /// executing.
    pub fn remember(&self, before: &mut PlansBefore, running: &PlanKey) -> Result<()> {
        for (key, held) in &self.plans {
            if before.0.contains_key(key) {
                continue;
            }
            let path = self.path_of(key);
            let journal = if key == running {
                None
            } else {
                let journal = StatePaths::for_plan(&self.root, &path)?.journal_file();
                let bytes = bytes_of(self.fs(), &journal)?;
                Some((journal, bytes))
            };
            before.0.insert(
                key.clone(),
                PlanBefore {
                    held: held.clone(),
                    dirty_since: self.dirty_since.get(key).copied(),
                    stale: self.live.stale_of(key),
                    file: bytes_of(self.fs(), &path)?,
                    journal,
                },
            );
        }
        Ok(())
    }

    /// Make every plan of `before` what it was: its copy here, its file, and its journal.
    ///
    /// A plan's file is written only while it still holds what this store last wrote. Somebody who
    /// edited it during the run keeps their edit, and the store refuses to write over it from then
    /// on ([`crate::RestructureError::PlanChangedOnDisk`]), as it does after any such edit. A plan
    /// unloaded during the run is not held again.
    pub fn put_back(&mut self, before: PlansBefore) -> Result<()> {
        let mut first_failure = None;
        for (key, plan) in before.0 {
            if let Err(failure) = self.put_one_back(&key, plan) {
                first_failure.get_or_insert(failure);
            }
        }
        first_failure.map_or(Ok(()), Err)
    }

    fn put_one_back(&mut self, key: &PlanKey, before: PlanBefore) -> Result<()> {
        if let Some((journal, bytes)) = &before.journal {
            write_or_remove(self.fs(), journal, bytes.as_deref())?;
        }
        let Some(held) = self.plans.get_mut(key) else {
            return Ok(());
        };
        let last_written = std::mem::replace(held, before.held).on_disk;
        match before.dirty_since {
            Some(since) => self.dirty_since.insert(key.clone(), since),
            None => self.dirty_since.remove(key),
        };
        self.live.set_stale_of(key, before.stale);

        let path = self.path_of(key);
        let now = bytes_of(self.fs(), &path)?;
        if now.as_deref().map(hash_of) != Some(last_written) {
            return Ok(());
        }
        write_or_remove(self.fs(), &path, before.file.as_deref())
    }
}
