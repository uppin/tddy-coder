//! Session directory → Connection list display fields (TUI status bar parity).
//!
//! Used when building enriched `SessionEntry` for `ListSessions`. Mapping from
//! `.session.yaml` and `changeset.yaml` (parity with TUI `format_status_bar`):
//!
//! | Column (web)     | Source |
//! |------------------|--------|
//! | Goal             | `changeset.yaml` → session row matching `.session.yaml` `session_id`: `tag` (workflow goal id) |
//! | Workflow (state) | `changeset.state.current` (named workflow state, e.g. Red, Init) |
//! | Elapsed          | Wall time since the last `state.history` transition whose `state` matches `state.current` (`at` RFC3339); if none, `state.updated_at` |
//! | Agent            | Matching session row: `agent` |
//! | Model            | `changeset.models[tag]` for that row’s `tag` |

use std::path::Path;
use std::time::Duration;

use chrono::{DateTime, Utc};
use tddy_changeset_api::api::changeset::{Changeset, SessionEntry as CsSessionEntry};
use tddy_changeset_api::api::session_metadata::read_session_metadata_on;
use tddy_changeset_api::api::store::read_changeset_on;
use tddy_changeset_format::elapsed_format::format_elapsed_compact;
use tddy_service_interface::proto::session::{
    SessionContextDocKind as ProtoContextDocKind, SessionEntry as ProtoSessionEntry,
};

use tddy_session_files_api::api::context_docs::{ContextDocKind, SessionContextDocs};

/// Display strings aligned with the TUI status bar (goal, state, elapsed, agent, model).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionListStatusDisplay {
    pub workflow_goal: String,
    pub workflow_state: String,
    pub elapsed_display: String,
    pub agent: String,
    pub model: String,
    /// Granular activity status for claude-cli sessions (e.g. "Running", "WaitingForInput").
    /// Empty string for tool/workflow sessions.
    pub activity_status: String,
    /// Back-reference to the orchestrating PR-stack session (from `Changeset.orchestrator_session_id`).
    /// Empty string for non-child sessions or when absent.
    pub orchestrator_session_id: String,
    /// Active workflow recipe name (from `Changeset.recipe`). Empty string when absent.
    pub recipe: String,
    /// JSON-serialized PR stack (the PR DAG) the session's `queue_id` names, present only on
    /// orchestrator sessions. Empty string when the session has none.
    pub work_queue_json: String,
    /// The stack the session's changeset names (`Changeset.queue_id`, proto field 38). Empty when
    /// the session names none.
    pub queue_id: String,
    /// The session's git branch (from `Changeset.branch`). Empty when the session has no branch
    /// yet. Lets the PR-Stack view resolve the in-progress child session for a planned node by
    /// branch.
    pub branch: String,
}

impl SessionListStatusDisplay {
    fn all_placeholders() -> Self {
        let p = "—".to_string();
        Self {
            workflow_goal: p.clone(),
            workflow_state: p.clone(),
            elapsed_display: p.clone(),
            agent: p.clone(),
            model: p,
            activity_status: String::new(),
            orchestrator_session_id: String::new(),
            recipe: String::new(),
            work_queue_json: String::new(),
            queue_id: String::new(),
            branch: String::new(),
        }
    }
}

/// Serialize the work queue a session owns to JSON for the `work_queue_json` proto field; empty
/// string when the session owns none or on a read or serialization failure (logged, never
/// propagated as an error — enrichment is best-effort display data).
///
/// The queue is the one the session owns (`<session dir>/work-queue.yaml`, `#workqueue` 5/14).
///
/// Public because `tddy-daemon-rpc`'s work-queue family reuses it to serialize its responses'
/// `work_queue_json` in the exact wire shape the web already knows how to parse.
pub fn work_queue_json_of(
    fs: &std::sync::Arc<dyn tddy_fs_contract::Fs>,
    session_dir: &Path,
) -> String {
    owned_queue(fs, session_dir).json
}

/// The queue a session owns, as a listing row shows it — read once per row.
struct OwnedQueue {
    /// The queue's id — the owning session's own — or empty when it owns none.
    queue_id: String,
    /// The queue as JSON, or empty (see [`work_queue_json_of`]).
    json: String,
}

fn owned_queue(fs: &std::sync::Arc<dyn tddy_fs_contract::Fs>, session_dir: &Path) -> OwnedQueue {
    let none = || OwnedQueue {
        queue_id: String::new(),
        json: String::new(),
    };
    let stack = match tddy_changeset_api::api::store::read_session_stack(
        std::sync::Arc::clone(fs),
        session_dir,
    ) {
        Ok(Some(stack)) => stack,
        Ok(None) => return none(),
        Err(e) => {
            log::warn!(
                target: "tddy_daemon::session_list_enrichment",
                "failed to read the work queue of {}: {e}",
                session_dir.display()
            );
            return none();
        }
    };
    let json = serde_json::to_string(&stack).unwrap_or_else(|e| {
        log::warn!(
            target: "tddy_daemon::session_list_enrichment",
            "failed to serialize the work queue of {}: {e}",
            session_dir.display()
        );
        String::new()
    });
    OwnedQueue {
        queue_id: session_dir
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default(),
        json,
    }
}

fn parse_rfc3339_utc(s: &str) -> Option<DateTime<Utc>> {
    DateTime::parse_from_rfc3339(s)
        .ok()
        .map(|dt| dt.with_timezone(&Utc))
}

/// Instant when the current workflow state began (last history entry matching `state.current`).
fn current_step_started_at(changeset: &Changeset) -> Option<DateTime<Utc>> {
    let current = &changeset.state.current;
    for t in changeset.state.history.iter().rev() {
        if t.state == *current {
            return parse_rfc3339_utc(&t.at);
        }
    }
    parse_rfc3339_utc(&changeset.state.updated_at)
}

/// Human-readable elapsed for the current workflow step from persisted `changeset.yaml` timestamps.
pub fn elapsed_display_for_changeset(changeset: &Changeset) -> String {
    let Some(start) = current_step_started_at(changeset) else {
        log::debug!(
            target: "tddy_daemon::session_list_enrichment",
            "elapsed_display: could not parse step start time"
        );
        return "—".to_string();
    };
    let now = Utc::now();
    let delta = now.signed_duration_since(start);
    let secs = delta.num_seconds();
    if secs < 0 {
        log::debug!(
            target: "tddy_daemon::session_list_enrichment",
            "elapsed_display: negative delta (clock skew?), using 0s"
        );
        return format_elapsed_compact(Duration::ZERO);
    }
    let d = Duration::from_secs(secs as u64);
    let out = format_elapsed_compact(d);
    log::debug!(
        target: "tddy_daemon::session_list_enrichment",
        "elapsed_display: start={start} now={now} -> {out}"
    );
    out
}

fn find_session_row<'a>(changeset: &'a Changeset, session_id: &str) -> Option<&'a CsSessionEntry> {
    changeset.sessions.iter().find(|s| s.id == session_id)
}

/// Derive list-row status fields from a session directory (`.session.yaml`, `changeset.yaml`).
pub fn session_list_status_from_session_dir(
    fs: &std::sync::Arc<dyn tddy_fs_contract::Fs>,
    agents: Option<&dyn tddy_coding_agent_specs_api::api::CodingAgents>,
    session_dir: &Path,
) -> anyhow::Result<SessionListStatusDisplay> {
    // `debug!`, not `info!`: this is called per row of a polled session list, and now also on the
    // label lookup behind every reported hook — at INFO a dozen busy agents would bury the daemon
    // log in it.
    log::debug!(
        target: "tddy_daemon::session_list_enrichment",
        "enriching session list row for {}",
        session_dir.display()
    );

    let Some(meta) = read_or_log(
        ".session.yaml",
        session_dir,
        read_session_metadata_on(&**fs, session_dir),
    ) else {
        return Ok(SessionListStatusDisplay::all_placeholders());
    };

    let session_type = meta.session_type.as_deref().unwrap_or_default();
    if runs_no_workflow(agents, session_type) {
        let changeset = read_changeset_on(&**fs, session_dir).ok();
        return Ok(cli_harness_row(
            fs,
            session_dir,
            &meta,
            session_type,
            changeset,
        ));
    }

    let Some(changeset) = read_or_log(
        "changeset.yaml",
        session_dir,
        read_changeset_on(&**fs, session_dir),
    ) else {
        return Ok(SessionListStatusDisplay::all_placeholders());
    };

    let workflow_state = changeset.state.current.to_string();
    let elapsed_display = elapsed_display_for_changeset(&changeset);

    let Some(row) = find_session_row(&changeset, &meta.session_id) else {
        log::debug!(
            target: "tddy_daemon::session_list_enrichment",
            "session_id {} not found in changeset sessions list; showing state/elapsed only",
            meta.session_id
        );
        return Ok(state_only_row(
            fs,
            session_dir,
            &changeset,
            workflow_state,
            elapsed_display,
        ));
    };

    Ok(workflow_row(
        fs,
        session_dir,
        &changeset,
        row,
        workflow_state,
        elapsed_display,
    ))
}

/// The value of a read of `file` in `session_dir`, or `None` after logging why it is absent.
fn read_or_log<T, E: std::fmt::Display>(
    file: &str,
    session_dir: &Path,
    read: Result<T, E>,
) -> Option<T> {
    read.map_err(|e| {
        log::debug!(
            target: "tddy_daemon::session_list_enrichment",
            "no readable {file} in {}: {e}",
            session_dir.display()
        );
    })
    .ok()
}

// CLI harness sessions (claude-cli, cursor-cli, opencode-cli, ...) run no workflow — read
// agent/model/activity_status from metadata. The agent is the session type. A start that
// creates a worktree still writes a changeset recording the branch it created; sessions
// started before that have none, and list without a branch.
// A CLI session's type is one a coding agent declares (`agents`' session types), so the
// declaration is the test — any agent's CLI session, dropped-in included, runs no workflow.
fn runs_no_workflow(
    agents: Option<&dyn tddy_coding_agent_specs_api::api::CodingAgents>,
    session_type: &str,
) -> bool {
    agents
        .and_then(|agents| agents.for_session_type(session_type))
        .is_some()
}

fn state_only_row(
    fs: &std::sync::Arc<dyn tddy_fs_contract::Fs>,
    session_dir: &Path,
    changeset: &Changeset,
    workflow_state: String,
    elapsed_display: String,
) -> SessionListStatusDisplay {
    let queue = owned_queue(fs, session_dir);
    SessionListStatusDisplay {
        workflow_goal: "—".to_string(),
        workflow_state,
        elapsed_display,
        agent: "—".to_string(),
        model: "—".to_string(),
        activity_status: String::new(),
        orchestrator_session_id: changeset
            .orchestrator_session_id
            .clone()
            .unwrap_or_default(),
        recipe: changeset.recipe.clone().unwrap_or_default(),
        work_queue_json: queue.json,
        queue_id: queue.queue_id,
        branch: changeset.branch.clone().unwrap_or_default(),
    }
}

fn workflow_row(
    fs: &std::sync::Arc<dyn tddy_fs_contract::Fs>,
    session_dir: &Path,
    changeset: &Changeset,
    row: &CsSessionEntry,
    workflow_state: String,
    elapsed_display: String,
) -> SessionListStatusDisplay {
    let workflow_goal = row.tag.clone();
    let agent = row.agent.clone();
    let model = resolve_model_label_for_tag(changeset, &row.tag).unwrap_or_else(|| "—".to_string());

    log::debug!(
        target: "tddy_daemon::session_list_enrichment",
        "enriched session {}: goal={} state={} agent={} model={} elapsed={}",
        row.id,
        workflow_goal,
        workflow_state,
        agent,
        model,
        elapsed_display
    );

    let queue = owned_queue(fs, session_dir);
    SessionListStatusDisplay {
        workflow_goal,
        workflow_state,
        elapsed_display,
        agent,
        model,
        activity_status: String::new(),
        orchestrator_session_id: changeset
            .orchestrator_session_id
            .clone()
            .unwrap_or_default(),
        recipe: changeset.recipe.clone().unwrap_or_default(),
        work_queue_json: queue.json,
        queue_id: queue.queue_id,
        branch: changeset.branch.clone().unwrap_or_default(),
    }
}

fn cli_harness_row(
    fs: &std::sync::Arc<dyn tddy_fs_contract::Fs>,
    session_dir: &Path,
    meta: &tddy_changeset_api::api::session_metadata::SessionMetadata,
    session_type: &str,
    changeset: Option<Changeset>,
) -> SessionListStatusDisplay {
    SessionListStatusDisplay {
        workflow_goal: String::new(),
        workflow_state: String::new(),
        elapsed_display: String::new(),
        agent: session_type.to_string(),
        model: meta.model.clone().unwrap_or_default(),
        activity_status: meta.activity_status.clone().unwrap_or_default(),
        orchestrator_session_id: changeset
            .as_ref()
            .and_then(|c| c.orchestrator_session_id.clone())
            .unwrap_or_default(),
        recipe: changeset
            .as_ref()
            .and_then(|c| c.recipe.clone())
            .unwrap_or_default(),
        work_queue_json: String::new(),
        queue_id: owned_queue(fs, session_dir).queue_id,
        branch: changeset.and_then(|c| c.branch).unwrap_or_default(),
    }
}

/// Maps `changeset.models[tag]` to the effective model label.
pub fn resolve_model_label_for_tag(changeset: &Changeset, tag: &str) -> Option<String> {
    let out = changeset.models.get(tag).cloned();
    log::debug!(
        target: "tddy_daemon::session_list_enrichment",
        "resolve_model_label_for_tag({tag:?}) -> {out:?}"
    );
    out
}

/// Map a context doc's kind to its wire enum.
fn proto_context_doc_kind(kind: ContextDocKind) -> ProtoContextDocKind {
    match kind {
        ContextDocKind::Manifest => ProtoContextDocKind::Manifest,
        ContextDocKind::Attachment => ProtoContextDocKind::Attachment,
    }
}

/// Whether the session in `session_dir` still holds a worktree a close would remove: its type owns
/// one ([`crate::session_deletion::worktree_removal_applies_to`]), it records one, no close removed
/// it (the directory's `worktree-removed` marker), and — on this host — it is a daemon-managed
/// worktree whose path exists. A worktree on the session's target counts as held until a close
/// removes it: telling otherwise would take a round trip to the target per listed session.
pub fn holds_worktree(
    fs: &std::sync::Arc<dyn tddy_fs_contract::Fs>,
    agents: Option<&dyn tddy_coding_agent_specs_api::api::CodingAgents>,
    session_dir: &Path,
) -> bool {
    let Ok(meta) = read_session_metadata_on(&**fs, session_dir) else {
        return false;
    };
    let session_type = meta.session_type.as_deref().unwrap_or_default();
    let Some(worktree) = meta.repo_path.as_deref() else {
        return false;
    };
    if !crate::session_deletion::worktree_removal_applies_to(agents, session_type)
        || tddy_worktree_service_rules::removed_marker::worktree_removal_recorded_on(
            &**fs,
            session_dir,
        )
    {
        return false;
    }
    if meta.target.is_some() {
        return true;
    }
    let worktree = Path::new(worktree);
    tddy_session_activity_rules::managed_worktree::is_daemon_managed_worktree(worktree)
        && worktree.exists()
}

/// Copies enrichment display strings into a proto `SessionEntry` (daemon list path).
pub fn apply_session_list_status_to_proto(
    context_docs: &dyn SessionContextDocs,
    fs: &std::sync::Arc<dyn tddy_fs_contract::Fs>,
    agents: Option<&dyn tddy_coding_agent_specs_api::api::CodingAgents>,
    session_dir: &Path,
    entry: &mut ProtoSessionEntry,
) -> anyhow::Result<()> {
    log::debug!(
        target: "tddy_daemon::session_list_enrichment",
        "apply_session_list_status_to_proto session_id={}",
        entry.session_id
    );
    let status = session_list_status_from_session_dir(fs, agents, session_dir)?;
    entry.workflow_goal = status.workflow_goal;
    entry.workflow_state = status.workflow_state;
    entry.elapsed_display = status.elapsed_display;
    entry.agent = status.agent;
    entry.model = status.model;
    entry.activity_status = status.activity_status;
    entry.orchestrator_session_id = status.orchestrator_session_id;
    entry.work_queue_json = status.work_queue_json;
    entry.owns_work_queue = !status.queue_id.is_empty();
    entry.holds_worktree = holds_worktree(fs, agents, session_dir);
    entry.work_queue_id = status.queue_id;
    entry.branch = status.branch;
    entry.pending_elicitation =
        crate::pending_elicitation::pending_elicitation_for_session_dir(&**fs, session_dir);
    entry.context_docs = context_docs
        .context_docs_for_session(&status.recipe, session_dir)
        .into_iter()
        .map(
            |doc| tddy_service_interface::proto::session::SessionContextDoc {
                key: doc.key,
                basename: doc.basename,
                path: doc.path.to_string_lossy().into_owned(),
                relative_path: doc.relative_path,
                description: doc.description,
                exists: doc.exists,
                kind: proto_context_doc_kind(doc.kind) as i32,
                size_bytes: doc.size_bytes,
            },
        )
        .collect();
    entry.recipe = status.recipe;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    use tddy_changeset_api::api::store::read_changeset_on;
    use tempfile::tempdir;

    #[test]
    fn elapsed_display_for_changeset_matches_fixture_history() {
        let dir = tempdir().unwrap();
        let session_dir = dir.path();
        fs::write(
            session_dir.join(tddy_changeset_api::api::session_metadata::SESSION_METADATA_FILENAME),
            r"session_id: fixture-sess-elapsed
project_id: proj-1
created_at: '2026-03-28T10:00:00Z'
updated_at: '2026-03-28T12:00:00Z'
status: active
repo_path: /tmp/repo
pid: 42
",
        )
        .unwrap();
        fs::write(
            session_dir.join("changeset.yaml"),
            r"version: 1
models:
  acceptance-tests: sonnet-4
sessions:
  - id: fixture-sess-elapsed
    agent: claude
    tag: acceptance-tests
    created_at: '2026-03-28T10:00:00Z'
state:
  current: Red
  session_id: fixture-sess-elapsed
  updated_at: '2026-03-28T12:00:00Z'
  history:
    - state: Init
      at: '2026-03-28T11:00:00Z'
    - state: Red
      at: '2026-03-28T12:00:00Z'
",
        )
        .unwrap();
        let cs =
            read_changeset_on(&tddy_fs_testing::DiskFs, session_dir).expect("fixture changeset");
        let got = elapsed_display_for_changeset(&cs);
        assert_ne!(got, "—");
        assert!(got.contains('m') || got.contains('s') || got.contains('h'));
    }

    #[test]
    fn resolve_model_label_maps_models_section_for_tag() {
        let dir = tempdir().unwrap();
        let session_dir = dir.path();
        fs::write(
            session_dir.join("changeset.yaml"),
            r"version: 1
models:
  acceptance-tests: sonnet-4
sessions: []
state:
  current: Init
  updated_at: '2026-03-28T10:00:00Z'
  history: []
",
        )
        .unwrap();
        let cs =
            read_changeset_on(&tddy_fs_testing::DiskFs, session_dir).expect("fixture changeset");
        assert_eq!(
            resolve_model_label_for_tag(&cs, "acceptance-tests").as_deref(),
            Some("sonnet-4")
        );
    }

    #[test]
    fn pending_elicitation_for_session_dir_reads_metadata_flag() {
        use tddy_changeset_api::api::session_metadata::SessionMetadata;
        let dir = tempdir().unwrap();
        let session_dir = dir.path().join("sess-pe-unit-1");
        fs::create_dir_all(&session_dir).unwrap();
        let metadata = SessionMetadata {
            owner_subject: None,
            display_name: None,
            effort: None,
            session_id: "sess-pe-unit-1".to_string(),
            project_id: "proj-1".to_string(),
            created_at: "2026-03-28T10:00:00Z".to_string(),
            updated_at: "2026-03-28T12:00:00Z".to_string(),
            status: "active".to_string(),
            repo_path: None,
            pid: None,
            tool: None,
            livekit_room: None,
            pending_elicitation: true,
            previous_session_id: None,
            session_type: None,
            model: None,
            cursor_chat_id: None,
            harness_resume_token: None,
            activity_status: None,
            hook_token: None,
            sandbox: None,
            agent: None,
            recipe: None,
            agents: Vec::new(),
            agents_rev: 0,
            legacy_specialized_agents: Vec::new(),
            codebase_daemon_instance_id: None,
            codebase_session_id: None,
            agent_daemon_instance_id: None,
            agent_session_id: None,
            ssh_config_host: None,
            target: None,
            managed_codebase: false,
            session_role: None,
            tmux_session: None,
            orchestration_mark: None,
            agent_conversations: Vec::new(),
        };
        tddy_changeset_api::api::session_metadata::write_session_metadata_on(
            &tddy_fs_testing::DiskFs,
            &session_dir,
            &metadata,
        )
        .unwrap();
        assert!(
            crate::pending_elicitation::pending_elicitation_for_session_dir(
                &tddy_fs_testing::DiskFs,
                &session_dir
            ),
            "pending_elicitation in .session.yaml must map to the Connection list flag"
        );
    }
}
