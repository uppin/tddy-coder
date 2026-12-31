use std::sync::Arc;

use std::path::Path;

use crate::session_notifications::SessionNotificationBus;
use tddy_changeset_api::api::session_label::session_display_label;
use tddy_daemon_kernel_api::api::session_notification::SessionNotification;

/// A session's display label, read from the same values `ListSessions` reports to the drawer:
/// `repo_path` from `.session.yaml` and `workflow_goal` from the session-list enrichment.
///
/// Reading a different source — the worktree recorded in `changeset.yaml`, say — would name
/// sessions correctly right up until the two disagreed, and the whole point of the shared rule is
/// that the chat and the drawer cannot disagree. A session directory that is missing or unreadable
/// (a hook outracing session creation, a session deleted with a report in flight) falls to the
/// short session id rather than failing: a label is display text, and there is always one.
///
/// `agents` are the host's coding agents: a session whose type one of them declares runs no
/// workflow, so it has no goal to be named by.
pub fn resolve_session_label(
    fs: &std::sync::Arc<dyn tddy_fs_contract::Fs>,
    agents: Option<&dyn tddy_coding_agent_specs_api::api::CodingAgents>,
    sessions_base: &Path,
    session_id: &str,
) -> String {
    let session_dir = tddy_changeset_api::api::session_lifecycle::unified_session_dir_path(
        sessions_base,
        session_id,
    );

    let (display_name, repo_path) =
        tddy_changeset_api::api::session_metadata::read_session_metadata_on(&**fs, &session_dir)
            .map(|meta| {
                (
                    meta.display_name.unwrap_or_default(),
                    meta.repo_path.unwrap_or_default(),
                )
            })
            .unwrap_or_else(|e| {
                log::debug!(
                    target: "tddy_daemon::session_notifications",
                    "resolve_session_label: no readable .session.yaml for session {session_id}: {e}"
                );
                (String::new(), String::new())
            });

    // A name the session was given wins over anything derived, and costs nothing more to read.
    if !display_name.trim().is_empty() {
        return session_display_label(&display_name, "", "", session_id);
    }

    // The worktree wins outright when there is one, and there is one for most sessions — so ask
    // that first and skip the enrichment entirely. This runs on every reported hook, twice per
    // agent tool call, and the enrichment is a second parse of the file just read plus, for a
    // workflow session, its `changeset.yaml`. Reading a value the rule will not consult is the
    // difference between a cheap label and a per-tool-call file-parse tax.
    if let Some(basename) = tddy_changeset_api::api::session_label::label_from_repo_path(&repo_path)
    {
        return basename;
    }

    let workflow_goal = crate::session_list_enrichment::session_list_status_from_session_dir(
        fs,
        agents,
        &session_dir,
    )
    .map(|status| status.workflow_goal)
    .unwrap_or_else(|e| {
        log::debug!(
            target: "tddy_daemon::session_notifications",
            "resolve_session_label: could not enrich session {session_id}: {e}"
        );
        String::new()
    });

    session_display_label(&display_name, &repo_path, &workflow_goal, session_id)
}

/// What a publish site needs to raise a notification for a session: the bus, the OS user the
/// session belongs to, and the sessions directory its label is read from.
///
/// The three travel together because they are one fact — *whose* session this is — seen from three
/// sides. A publish without a label source would fall back to the session id and quietly undo the
/// parity FR1 exists for; a publish without an owner would raise a notification no client is
/// allowed to receive.
#[derive(Clone)]
pub struct SessionNotificationPublishing {
    pub bus: Arc<SessionNotificationBus>,
    /// The OS user whose sessions directory `sessions_base` is, and therefore the owner every
    /// notification raised through this context names.
    pub os_user: String,
    pub sessions_base: std::path::PathBuf,
    /// Where the label is read from.
    pub fs: std::sync::Arc<dyn tddy_fs_contract::Fs>,
}

impl SessionNotificationPublishing {
    /// Resolve `session_id`'s label and publish `build(label, os_user)`, when it yields a
    /// notification.
    ///
    /// `build` is handed the owner rather than reading it from anywhere else, so a notification
    /// raised here cannot name a user other than the one whose sessions directory its label came
    /// from.
    pub async fn publish_for_session(
        &self,
        session_id: &str,
        build: impl FnOnce(&str, &str) -> Option<SessionNotification>,
    ) {
        // A presenter observer follows a `tddy-coder` session, which runs a workflow: no coding
        // agent's session type is asked about, so none is passed.
        let label = resolve_session_label(&self.fs, None, &self.sessions_base, session_id);
        if let Some(notification) = build(&label, &self.os_user) {
            self.bus.publish(notification).await;
        }
    }
}

/// The shared label rule as the interface's [`SessionLabels`] port, so a leaf crate resolves a
/// session's label through the port the wiring links this rule behind, and the types unify at
/// the link.
///
/// `agents` is carried exactly as [`resolve_session_label`] takes it: a wiring that knows the
/// host's coding agents passes them, and one that does not passes `None` — a label is display
/// text either way.
pub struct SessionLabelRule {
    fs: std::sync::Arc<dyn tddy_fs_contract::Fs>,
    agents: Option<std::sync::Arc<dyn tddy_coding_agent_specs_api::api::CodingAgents>>,
}

impl SessionLabelRule {
    /// The rule reading session metadata through `fs`, with the host's coding agents when it
    /// knows them.
    pub fn new(
        fs: std::sync::Arc<dyn tddy_fs_contract::Fs>,
        agents: Option<std::sync::Arc<dyn tddy_coding_agent_specs_api::api::CodingAgents>>,
    ) -> Self {
        Self { fs, agents }
    }
}

impl crate::SessionLabels for SessionLabelRule {
    fn label_for(&self, sessions_base: &std::path::Path, session_id: &str) -> String {
        resolve_session_label(&self.fs, self.agents.as_deref(), sessions_base, session_id)
    }
}
