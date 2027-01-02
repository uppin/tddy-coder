use std::collections::HashMap;
use std::path::Path;
use tddy_changeset_format::session_lifecycle::unified_session_dir_path;
use tddy_daemon_kernel_api::api::live_sessions::LiveSessions;
use tddy_session_activity_api::api::session_records::{SessionEntry, SessionRecords};

/// One session as the target resolver reads it: its `.session.yaml`, its changeset's branch, and the
/// ref its worktree is diffed against.
pub(super) struct SessionRow {
    pub(super) entry: SessionEntry,
    pub(super) branch: String,
    pub(super) base_ref: String,
}
pub(super) fn session_rows(
    records: &dyn SessionRecords,
    fs: &std::sync::Arc<dyn tddy_fs_contract::Fs>,
    sessions_base: &Path,
    projects_dir: Option<&Path>,
    live: &LiveSessions,
) -> anyhow::Result<Vec<SessionRow>> {
    // A project's main branch is the diff base of every session in it, so each is read once.
    let mut main_branch_refs: HashMap<String, Option<String>> = HashMap::new();
    let mut rows = Vec::new();
    for entry in records.sessions_in(sessions_base, live)? {
        let session_dir = unified_session_dir_path(sessions_base, &entry.session_id);
        let changeset =
            tddy_changeset_api::api::store::read_changeset_on(fs.as_ref(), &session_dir).ok();
        let branch = changeset
            .as_ref()
            .and_then(|c| c.branch.clone())
            .unwrap_or_default();
        let recorded_base = changeset
            .and_then(|c| c.effective_worktree_integration_base_ref)
            .filter(|r| !r.trim().is_empty());
        let base_ref = match recorded_base {
            Some(base) => base,
            None => main_branch_refs
                .entry(entry.project_id.clone())
                .or_insert_with(|| {
                    let dir = projects_dir?;
                    tddy_projects::project_storage::find_project_on(
                        fs.as_ref(),
                        dir,
                        &entry.project_id,
                    )
                    .ok()
                    .flatten()
                    .and_then(|p| p.main_branch_ref)
                })
                .clone()
                .unwrap_or_default(),
        };
        rows.push(SessionRow {
            entry,
            branch,
            base_ref,
        });
    }
    Ok(rows)
}
