//! This host's session records, behind the interface's [`SessionRecords`] port: every method is
//! one call of the function that does the work, over the host's filesystem and coding agents.

use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use tddy_coding_agent_specs_api::api::CodingAgents;
use tddy_daemon_kernel_api::api::live_sessions::LiveSessions;
use tddy_git_exec_contract::GitProgram;
use tddy_projects_api::api::ProjectStore;
use tddy_rpc::Status;
use tddy_service_interface::proto::session::SessionEntry as ProtoSessionEntry;
use tddy_session_activity_api::api::session_labels::SessionLabels;
use tddy_session_activity_api::api::session_records::{
    AnswerWaitRecord, SessionCatalog, SessionDeletion, SessionEntry, SessionRecords,
};
use tddy_session_files_api::api::context_docs::SessionContextDocs;
use tddy_worktree_service_api::api::host_worktrees::HostWorktrees;
use tddy_worktree_service_rules::branch_owner::SessionListing;

/// The records of this host's sessions.
pub struct HostSessionRecords {
    fs: Arc<dyn tddy_fs_contract::Fs>,
    agents: Option<Arc<dyn CodingAgents>>,
}

impl HostSessionRecords {
    /// The records read and written through `fs`, with the host's coding agents when it knows
    /// them: what [`crate::session_deletion::delete_session_directory_on`] takes as `agents`.
    pub fn new(fs: Arc<dyn tddy_fs_contract::Fs>, agents: Option<Arc<dyn CodingAgents>>) -> Self {
        Self { fs, agents }
    }
}

impl SessionLabels for HostSessionRecords {
    fn label_for(&self, sessions_base: &Path, session_id: &str) -> String {
        crate::session_notification_publishing::resolve_session_label(
            &self.fs,
            self.agents.as_deref(),
            sessions_base,
            session_id,
        )
    }
}

impl SessionCatalog for HostSessionRecords {
    fn sessions_in(
        &self,
        sessions_base: &Path,
        live: &LiveSessions,
    ) -> anyhow::Result<Vec<SessionEntry>> {
        crate::session_reader::list_sessions_in_dir_on(&*self.fs, sessions_base, live)
    }

    fn branch_claims(&self, live: LiveSessions) -> Box<dyn SessionListing> {
        Box::new(crate::session_reader::DaemonSessionListing::new(
            Arc::clone(&self.fs),
            live,
        ))
    }

    fn enrich_row(
        &self,
        context_docs: &dyn SessionContextDocs,
        session_dir: &Path,
        entry: &mut ProtoSessionEntry,
    ) -> anyhow::Result<()> {
        crate::session_list_enrichment::apply_session_list_status_to_proto(
            context_docs,
            &self.fs,
            self.agents.as_deref(),
            session_dir,
            entry,
        )
    }

    fn work_queue_json(&self, session_dir: &Path) -> String {
        crate::session_list_enrichment::work_queue_json_of(&self.fs, session_dir)
    }
}

impl SessionDeletion for HostSessionRecords {
    fn worktree_removal_applies_to(&self, session_type: &str) -> bool {
        crate::session_deletion::worktree_removal_applies_to(self.agents.as_deref(), session_type)
    }

    fn records_its_own_worktree(&self, session_dir: &Path, worktree: &Path) -> bool {
        crate::session_deletion::records_its_own_worktree(&*self.fs, session_dir, worktree)
    }

    fn delete_session_directory(
        &self,
        git: &GitProgram,
        sessions_base: &Path,
        session_id: &str,
        projects: Option<(&dyn ProjectStore, &Path)>,
        worktrees: Option<&dyn HostWorktrees>,
    ) -> Result<(), Status> {
        crate::session_deletion::delete_session_directory_on(
            git,
            &*self.fs,
            sessions_base,
            session_id,
            projects,
            self.agents.as_deref(),
            worktrees,
        )
    }

    fn delete_session_directory_keeping_worktree(
        &self,
        sessions_base: &Path,
        session_id: &str,
    ) -> Result<(), Status> {
        crate::session_deletion::delete_session_directory_keeping_worktree(
            &*self.fs,
            sessions_base,
            session_id,
        )
    }
}

impl AnswerWaitRecord for HostSessionRecords {
    fn record_answer_wait(&self, session_dir: &Path, wait: Duration) -> std::io::Result<()> {
        crate::answer_wait::record_answer_wait_on(&*self.fs, session_dir, wait)
    }
}

impl SessionRecords for HostSessionRecords {}
