//! The automations of every project on this host, persisted per project at
//! `<data dir>/projects/<project_id>/automations.json` (whole-file atomic rewrite on every change,
//! as `session-watches.json`).

use std::path::Path;

use crate::error::AutomationError;
use crate::model::{Automation, AutomationPatch, NewAutomation, ProjectScope, RunState};

/// The store. Every call is scoped to one project and OS user; [`AutomationStore::all`] is the
/// engine's view across them.
pub struct AutomationStore {
    // TODO(engine): implement
    _private: (),
}

impl AutomationStore {
    /// Open the store over `data_dir`, loading every project's file. A run that came due before
    /// `now_unix_ms` (while the daemon was down) is skipped: each automation's next run is the next
    /// one after `now_unix_ms`. A pending run is kept.
    pub fn open(data_dir: &Path, now_unix_ms: u64) -> Result<Self, AutomationError> {
        let _ = (data_dir, now_unix_ms);
        // TODO(engine): implement
        todo!("AutomationStore::open")
    }

    /// Create an automation in `scope`, validated and with its first run computed.
    pub fn create(
        &self,
        scope: &ProjectScope,
        new: NewAutomation,
        now_unix_ms: u64,
    ) -> Result<Automation, AutomationError> {
        let _ = (scope, new, now_unix_ms);
        // TODO(engine): implement
        todo!("AutomationStore::create")
    }

    /// `scope`'s automations, oldest first.
    pub fn list(&self, scope: &ProjectScope) -> Vec<Automation> {
        let _ = scope;
        // TODO(engine): implement
        todo!("AutomationStore::list")
    }

    /// One of `scope`'s automations.
    pub fn get(
        &self,
        scope: &ProjectScope,
        automation_id: &str,
    ) -> Result<Automation, AutomationError> {
        let _ = (scope, automation_id);
        // TODO(engine): implement
        todo!("AutomationStore::get")
    }

    /// Apply `patch`. A changed trigger is re-anchored at `now_unix_ms` and its next run recomputed;
    /// a changed target, or disabling, drops a pending run.
    pub fn update(
        &self,
        scope: &ProjectScope,
        automation_id: &str,
        patch: AutomationPatch,
        now_unix_ms: u64,
    ) -> Result<Automation, AutomationError> {
        let _ = (scope, automation_id, patch, now_unix_ms);
        // TODO(engine): implement
        todo!("AutomationStore::update")
    }

    /// Delete one of `scope`'s automations.
    pub fn delete(&self, scope: &ProjectScope, automation_id: &str) -> Result<(), AutomationError> {
        let _ = (scope, automation_id);
        // TODO(engine): implement
        todo!("AutomationStore::delete")
    }

    /// Every automation on this host — the engine's view.
    pub fn all(&self) -> Vec<Automation> {
        // TODO(engine): implement
        todo!("AutomationStore::all")
    }

    /// Replace one automation's run state (the engine's write).
    pub fn put_state(
        &self,
        scope: &ProjectScope,
        automation_id: &str,
        state: RunState,
    ) -> Result<(), AutomationError> {
        let _ = (scope, automation_id, state);
        // TODO(engine): implement
        todo!("AutomationStore::put_state")
    }
}
