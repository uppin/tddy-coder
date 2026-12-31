//! The automations of every project on this host, persisted per project at
//! `<data dir>/projects/<project_id>/automations.json` (whole-file atomic rewrite on every change,
//! as `session-watches.json`).

use std::collections::BTreeMap;
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};

use crate::api::error::AutomationError;
use crate::api::host_automations::{AutomationRuns, HostAutomations};
use crate::api::ports::AutomationPorts;
use crate::engine::AutomationEngine;
use crate::limits::{MAX_AUTOMATIONS_PER_PROJECT, MAX_TEXT_BYTES};
use crate::model::{
    Action, ArmedRun, Automation, AutomationPatch, NewAutomation, ProjectScope, RunState,
};
use crate::schedule::{next_run, validate_trigger};

const FILE_NAME: &str = "automations.json";

/// The store. Every call is scoped to one project and OS user; [`AutomationStore::all`] is the
/// engine's view across them.
pub struct AutomationStore {
    data_dir: PathBuf,
    /// The automations clock: the instant the store was opened at, advanced by the engine to every
    /// `now` it acts at ([`AutomationEngine`](crate::AutomationEngine) ticks and releases). What a
    /// daemon's automation tools anchor a new or changed trigger to — the same clock the engine
    /// runs on, never a second one.
    now_unix_ms: std::sync::atomic::AtomicU64,
    /// Each project's automations, oldest first, keyed by project id.
    projects: Mutex<BTreeMap<String, Vec<Automation>>>,
}

impl AutomationStore {
    /// The automations clock: when the store was opened, advanced to every `now` the engine has
    /// acted at since.
    pub fn now_unix_ms(&self) -> u64 {
        self.now_unix_ms.load(std::sync::atomic::Ordering::Relaxed)
    }

    /// Advance the automations clock to `now_unix_ms`. It never runs backwards.
    pub fn advance_clock(&self, now_unix_ms: u64) {
        self.now_unix_ms
            .fetch_max(now_unix_ms, std::sync::atomic::Ordering::Relaxed);
    }

    /// Open the store over `data_dir`, loading every project's file. A run that came due before
    /// `now_unix_ms` (while the daemon was down) is skipped: each automation's next run is the next
    /// one after `now_unix_ms`. A pending run is kept.
    pub fn open(data_dir: &Path, now_unix_ms: u64) -> Result<Self, AutomationError> {
        let mut projects = BTreeMap::new();
        let root = data_dir.join("projects");
        let entries = match fs::read_dir(&root) {
            Ok(entries) => Some(entries),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
            Err(e) => return Err(store_error(&root, e)),
        };
        for entry in entries.into_iter().flatten() {
            let entry = entry.map_err(|e| store_error(&root, e))?;
            // A project's automations live in a directory of its own. The projects registry
            // (`projects.yaml`) lives beside them, and anything else that is not a directory keeps
            // no automations: skip it as the watches store skips a project with no watches file.
            if !entry.path().is_dir() {
                continue;
            }
            let file = entry.path().join(FILE_NAME);
            let bytes = match fs::read(&file) {
                Ok(bytes) => bytes,
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
                Err(e) => return Err(store_error(&file, e)),
            };
            let mut automations: Vec<Automation> =
                serde_json::from_slice(&bytes).map_err(|e| store_error(&file, e))?;
            let project_id = entry.file_name().to_string_lossy().into_owned();
            for automation in &mut automations {
                skip_missed_runs(automation, now_unix_ms);
            }
            projects.insert(project_id, automations);
        }
        Ok(Self {
            data_dir: data_dir.to_path_buf(),
            now_unix_ms: std::sync::atomic::AtomicU64::new(now_unix_ms),
            projects: Mutex::new(projects),
        })
    }

    /// Create an automation in `scope`, validated and with its first run computed.
    pub fn create(
        &self,
        scope: &ProjectScope,
        new: NewAutomation,
        now_unix_ms: u64,
    ) -> Result<Automation, AutomationError> {
        validate_name(&new.name)?;
        validate_action(&new.action)?;
        validate_trigger(&new.trigger)?;
        let next_run = if new.enabled {
            next_run(&new.trigger, now_unix_ms, now_unix_ms)?
        } else {
            None
        };
        let automation = new_automation(scope, new, now_unix_ms, next_run);
        let mut projects = self.lock();
        let mut updated = projects.get(&scope.project_id).cloned().unwrap_or_default();
        let held = updated.iter().filter(|a| &a.scope == scope).count();
        if held >= MAX_AUTOMATIONS_PER_PROJECT {
            return Err(AutomationError::TooMany {
                limit: MAX_AUTOMATIONS_PER_PROJECT,
            });
        }
        updated.push(automation.clone());
        self.commit(&mut projects, &scope.project_id, updated)?;
        Ok(automation)
    }

    /// `scope`'s automations, oldest first.
    pub fn list(&self, scope: &ProjectScope) -> Vec<Automation> {
        self.lock()
            .get(&scope.project_id)
            .map(|automations| {
                automations
                    .iter()
                    .filter(|a| &a.scope == scope)
                    .cloned()
                    .collect()
            })
            .unwrap_or_default()
    }

    /// One of `scope`'s automations.
    pub fn get(
        &self,
        scope: &ProjectScope,
        automation_id: &str,
    ) -> Result<Automation, AutomationError> {
        self.list(scope)
            .into_iter()
            .find(|a| a.automation_id == automation_id)
            .ok_or_else(|| AutomationError::NotFound(automation_id.to_string()))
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
        let mut projects = self.lock();
        let mut automations = projects.get(&scope.project_id).cloned().unwrap_or_default();
        let automation = find_mut(&mut automations, scope, automation_id)?;
        let rescheduled = apply_patch(automation, patch, now_unix_ms)?;
        settle_state_after_update(automation, rescheduled, now_unix_ms)?;
        automation.updated_at_unix_ms = now_unix_ms;
        let result = automation.clone();
        self.commit(&mut projects, &scope.project_id, automations)?;
        Ok(result)
    }

    /// Delete one of `scope`'s automations.
    pub fn delete(&self, scope: &ProjectScope, automation_id: &str) -> Result<(), AutomationError> {
        let mut projects = self.lock();
        let mut automations = projects.get(&scope.project_id).cloned().unwrap_or_default();
        let before = automations.len();
        automations.retain(|a| !(&a.scope == scope && a.automation_id == automation_id));
        if automations.len() == before {
            return Err(AutomationError::NotFound(automation_id.to_string()));
        }
        self.commit(&mut projects, &scope.project_id, automations)
    }

    /// Every automation on this host — the engine's view.
    pub fn all(&self) -> Vec<Automation> {
        self.lock().values().flatten().cloned().collect()
    }

    /// Replace one automation's run state and its armed runs together (the engine's write), so a
    /// run that fires is never kept armed, nor one that arms lost, by a failed second write.
    pub fn put_progress(
        &self,
        scope: &ProjectScope,
        automation_id: &str,
        state: RunState,
        armed: Vec<ArmedRun>,
    ) -> Result<(), AutomationError> {
        let mut projects = self.lock();
        let mut automations = projects.get(&scope.project_id).cloned().unwrap_or_default();
        let automation = find_mut(&mut automations, scope, automation_id)?;
        automation.state = state;
        automation.armed = armed;
        self.commit(&mut projects, &scope.project_id, automations)
    }

    fn lock(&self) -> MutexGuard<'_, BTreeMap<String, Vec<Automation>>> {
        // A panic while holding the lock cannot leave the map half-written: changes are built on a
        // copy and swapped in after the file is written.
        self.projects
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// Write `automations` as `project_id`'s file, then make them the held state.
    fn commit(
        &self,
        projects: &mut BTreeMap<String, Vec<Automation>>,
        project_id: &str,
        automations: Vec<Automation>,
    ) -> Result<(), AutomationError> {
        self.write_project(project_id, &automations)?;
        projects.insert(project_id.to_string(), automations);
        Ok(())
    }

    fn write_project(
        &self,
        project_id: &str,
        automations: &[Automation],
    ) -> Result<(), AutomationError> {
        let mut components = Path::new(project_id).components();
        let is_one_name = matches!(
            (components.next(), components.next()),
            (Some(Component::Normal(_)), None)
        );
        if !is_one_name {
            return Err(AutomationError::Store(format!(
                "project id {project_id:?} is not a single path component"
            )));
        }
        let dir = self.data_dir.join("projects").join(project_id);
        let file = dir.join(FILE_NAME);
        let tmp = dir.join(format!("{FILE_NAME}.tmp"));
        fs::create_dir_all(&dir).map_err(|e| store_error(&dir, e))?;
        let bytes = serde_json::to_vec_pretty(automations).map_err(|e| store_error(&file, e))?;
        fs::write(&tmp, bytes).map_err(|e| store_error(&tmp, e))?;
        fs::rename(&tmp, &file).map_err(|e| store_error(&file, e))
    }
}

impl HostAutomations for AutomationStore {
    fn now_unix_ms(&self) -> u64 {
        AutomationStore::now_unix_ms(self)
    }

    fn create(
        &self,
        scope: &ProjectScope,
        new: NewAutomation,
        now_unix_ms: u64,
    ) -> Result<Automation, AutomationError> {
        AutomationStore::create(self, scope, new, now_unix_ms)
    }

    fn list(&self, scope: &ProjectScope) -> Vec<Automation> {
        AutomationStore::list(self, scope)
    }

    fn update(
        &self,
        scope: &ProjectScope,
        automation_id: &str,
        patch: AutomationPatch,
        now_unix_ms: u64,
    ) -> Result<Automation, AutomationError> {
        AutomationStore::update(self, scope, automation_id, patch, now_unix_ms)
    }

    fn delete(&self, scope: &ProjectScope, automation_id: &str) -> Result<(), AutomationError> {
        AutomationStore::delete(self, scope, automation_id)
    }

    fn engine(self: Arc<Self>, ports: Arc<dyn AutomationPorts>) -> Arc<dyn AutomationRuns> {
        Arc::new(AutomationEngine::new(self, ports))
    }
}

/// What a created automation is, from a validated `NewAutomation`: its first identity and state,
/// everything anchored at `now_unix_ms`.
fn new_automation(
    scope: &ProjectScope,
    new: NewAutomation,
    now_unix_ms: u64,
    next_run: Option<u64>,
) -> Automation {
    Automation {
        automation_id: uuid::Uuid::now_v7().to_string(),
        scope: scope.clone(),
        name: new.name,
        enabled: new.enabled,
        trigger: new.trigger,
        action: new.action,
        created_by_session_id: new.created_by_session_id,
        created_at_unix_ms: now_unix_ms,
        updated_at_unix_ms: now_unix_ms,
        trigger_set_at_unix_ms: now_unix_ms,
        state: RunState {
            next_run_at_unix_ms: next_run,
            last_run: None,
            pending: None,
        },
        armed: Vec::new(),
    }
}

/// Validate `patch` and apply it to `automation`. Answers whether the automation must be
/// rescheduled: a new trigger, re-anchored at `now_unix_ms`, or a re-enable.
fn apply_patch(
    automation: &mut Automation,
    patch: AutomationPatch,
    now_unix_ms: u64,
) -> Result<bool, AutomationError> {
    let mut rescheduled = false;
    if let Some(name) = patch.name {
        validate_name(&name)?;
        automation.name = name;
    }
    if let Some(trigger) = patch.trigger {
        validate_trigger(&trigger)?;
        if trigger != automation.trigger {
            automation.trigger = trigger;
            automation.trigger_set_at_unix_ms = now_unix_ms;
            // Runs the old trigger armed belong to it.
            automation.armed.clear();
            rescheduled = true;
        }
    }
    if let Some(action) = patch.action {
        validate_action(&action)?;
        let same_kind =
            std::mem::discriminant(&action) == std::mem::discriminant(&automation.action);
        if !same_kind || action.target_session_id() != automation.action.target_session_id() {
            automation.state.pending = None;
        }
        automation.action = action;
    }
    if let Some(enabled) = patch.enabled {
        rescheduled |= enabled && !automation.enabled;
        automation.enabled = enabled;
    }
    Ok(rescheduled)
}

/// What an updated automation's run state becomes: a disabled one runs never and holds nothing; a
/// rescheduled one runs at its trigger's next match from its new anchor.
fn settle_state_after_update(
    automation: &mut Automation,
    rescheduled: bool,
    now_unix_ms: u64,
) -> Result<(), AutomationError> {
    if !automation.enabled {
        automation.state.next_run_at_unix_ms = None;
        automation.state.pending = None;
        automation.armed.clear();
    } else if rescheduled {
        automation.state.next_run_at_unix_ms = next_run(
            &automation.trigger,
            now_unix_ms,
            automation.trigger_set_at_unix_ms,
        )?;
    }
    Ok(())
}

fn find_mut<'a>(
    automations: &'a mut [Automation],
    scope: &ProjectScope,
    automation_id: &str,
) -> Result<&'a mut Automation, AutomationError> {
    automations
        .iter_mut()
        .find(|a| &a.scope == scope && a.automation_id == automation_id)
        .ok_or_else(|| AutomationError::NotFound(automation_id.to_string()))
}

/// A run that came due while the store was closed is not caught up: the next run is the one after
/// `now_unix_ms`, and an armed run already due is dropped. A pending run is left as it was.
fn skip_missed_runs(automation: &mut Automation, now_unix_ms: u64) {
    if !automation.enabled {
        return;
    }
    automation
        .armed
        .retain(|run| run.due_at_unix_ms >= now_unix_ms);
    let overdue = automation
        .state
        .next_run_at_unix_ms
        .is_none_or(|next| next <= now_unix_ms);
    if !overdue {
        return;
    }
    match next_run(
        &automation.trigger,
        now_unix_ms,
        automation.trigger_set_at_unix_ms,
    ) {
        Ok(next) => automation.state.next_run_at_unix_ms = next,
        Err(e) => {
            log::error!(
                "automation {} has a trigger that no longer schedules: {e}",
                automation.automation_id
            );
            automation.state.next_run_at_unix_ms = None;
        }
    }
}

fn validate_name(name: &str) -> Result<(), AutomationError> {
    if name.trim().is_empty() {
        return Err(AutomationError::InvalidName(
            "the name must not be empty".to_string(),
        ));
    }
    Ok(())
}

fn validate_action(action: &Action) -> Result<(), AutomationError> {
    if action.target_session_id().trim().is_empty() {
        return Err(AutomationError::InvalidAction(
            "the target session id must not be empty".to_string(),
        ));
    }
    match action {
        Action::SendTurn { text, .. } | Action::PostMessage { text, .. } => validate_text(text),
        Action::ResumeSession {
            text: Some(text), ..
        } => validate_text(text),
        Action::StopSession { .. } | Action::ResumeSession { text: None, .. } => Ok(()),
    }
}

fn validate_text(text: &str) -> Result<(), AutomationError> {
    if text.trim().is_empty() {
        return Err(AutomationError::InvalidAction(
            "the text must not be empty".to_string(),
        ));
    }
    if text.len() > MAX_TEXT_BYTES {
        return Err(AutomationError::InvalidAction(format!(
            "the text is longer than {MAX_TEXT_BYTES} bytes"
        )));
    }
    Ok(())
}

fn store_error(path: &Path, cause: impl std::fmt::Display) -> AutomationError {
    AutomationError::Store(format!("{}: {cause}", path.display()))
}
