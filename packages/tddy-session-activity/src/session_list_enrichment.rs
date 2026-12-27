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
use tddy_git_exec_contract::GitProgram;

use chrono::{DateTime, Utc};
use tddy_core::{
    format_elapsed_compact, read_changeset_on, read_session_metadata_on, Changeset,
    SessionEntry as CsSessionEntry,
};
use tddy_service::proto::session::{
    SessionContextDocKind as ProtoContextDocKind, SessionEntry as ProtoSessionEntry,
};

use tddy_session_files::session_context_docs::ContextDocKind;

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
    let stack =
        match tddy_core::changeset::read_session_stack(std::sync::Arc::clone(fs), session_dir) {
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
    agents: Option<&tddy_coding_agent_specs::CodingAgentRegistry>,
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
    agents: Option<&tddy_coding_agent_specs::CodingAgentRegistry>,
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
    meta: &tddy_core::SessionMetadata,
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
    agents: Option<&tddy_coding_agent_specs::CodingAgentRegistry>,
    session_dir: &Path,
) -> bool {
    let Ok(meta) = tddy_core::read_session_metadata_on(&**fs, session_dir) else {
        return false;
    };
    let session_type = meta.session_type.as_deref().unwrap_or_default();
    let Some(worktree) = meta.repo_path.as_deref() else {
        return false;
    };
    if !crate::session_deletion::worktree_removal_applies_to(agents, session_type)
        || tddy_worktree_service::worktree_removed_marker::worktree_removal_recorded_on(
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
    crate::session_deletion::is_daemon_managed_worktree(worktree) && worktree.exists()
}

/// Copies enrichment display strings into a proto `SessionEntry` (daemon list path).
pub fn apply_session_list_status_to_proto(
    git: &GitProgram,
    fs: &std::sync::Arc<dyn tddy_fs_contract::Fs>,
    agents: Option<&tddy_coding_agent_specs::CodingAgentRegistry>,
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
    entry.context_docs = tddy_session_files::session_context_docs::context_docs_for_session_on(
        git,
        fs,
        &status.recipe,
        session_dir,
    )
    .into_iter()
    .map(|doc| tddy_service::proto::session::SessionContextDoc {
        key: doc.key,
        basename: doc.basename,
        path: doc.path.to_string_lossy().into_owned(),
        relative_path: doc.relative_path,
        description: doc.description,
        exists: doc.exists,
        kind: proto_context_doc_kind(doc.kind) as i32,
        size_bytes: doc.size_bytes,
    })
    .collect();
    entry.recipe = status.recipe;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    use tddy_core::read_changeset_on;
    use tempfile::tempdir;

    #[test]
    fn list_sessions_enrichment_matches_changeset_fixture() {
        let dir = tempdir().unwrap();
        let session_dir = dir.path();
        fs::write(
            session_dir.join(tddy_core::SESSION_METADATA_FILENAME),
            r"session_id: fixture-sess-1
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
  - id: fixture-sess-1
    agent: claude
    tag: acceptance-tests
    created_at: '2026-03-28T10:00:00Z'
state:
  current: Red
  session_id: fixture-sess-1
  updated_at: '2026-03-28T12:00:00Z'
  history:
    - state: Init
      at: '2026-03-28T11:00:00Z'
    - state: Red
      at: '2026-03-28T12:00:00Z'
",
        )
        .unwrap();

        let got = session_list_status_from_session_dir(
            &tddy_fs_testing::disk_fs(),
            Some(tddy_coding_agent_specs::CodingAgentRegistry::builtin_cached()),
            session_dir,
        )
        .unwrap();
        assert_eq!(got.workflow_goal, "acceptance-tests");
        assert_eq!(got.workflow_state, "Red");
        assert_eq!(got.agent, "claude");
        assert_eq!(got.model, "sonnet-4");
        assert_ne!(got.elapsed_display, "—");
    }

    #[test]
    fn elapsed_display_for_changeset_matches_fixture_history() {
        let dir = tempdir().unwrap();
        let session_dir = dir.path();
        fs::write(
            session_dir.join(tddy_core::SESSION_METADATA_FILENAME),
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
    fn apply_session_list_status_to_proto_updates_extended_fields() {
        let dir = tempdir().unwrap();
        let session_dir = dir.path();
        fs::write(
            session_dir.join(tddy_core::SESSION_METADATA_FILENAME),
            r"session_id: apply-proto-1
project_id: proj-1
created_at: '2026-03-28T10:00:00Z'
updated_at: '2026-03-28T12:00:00Z'
status: active
repo_path: /tmp/repo
pid: 0
",
        )
        .unwrap();
        fs::write(
            session_dir.join("changeset.yaml"),
            r"version: 1
models:
  acceptance-tests: sonnet-4
sessions:
  - id: apply-proto-1
    agent: claude
    tag: acceptance-tests
    created_at: '2026-03-28T10:00:00Z'
state:
  current: Red
  session_id: apply-proto-1
  updated_at: '2026-03-28T12:00:00Z'
  history:
    - state: Init
      at: '2026-03-28T11:00:00Z'
    - state: Red
      at: '2026-03-28T12:00:00Z'
",
        )
        .unwrap();

        let mut proto = ProtoSessionEntry {
            display_name: String::new(),
            session_id: "apply-proto-1".to_string(),
            created_at: String::new(),
            status: String::new(),
            repo_path: String::new(),
            pid: 0,
            is_active: false,
            project_id: String::new(),
            daemon_instance_id: String::new(),
            workflow_goal: String::new(),
            workflow_state: String::new(),
            elapsed_display: String::new(),
            agent: String::new(),
            model: String::new(),
            pending_elicitation: false,
            activity_status: String::new(),
            tool: String::new(),
            session_type: String::new(),
            updated_at: String::new(),
            livekit_room: String::new(),
            previous_session_id: String::new(),
            orchestrator_session_id: String::new(),
            recipe: String::new(),
            work_queue_json: String::new(),
            bytes_in: 0,
            bytes_out: 0,
            last_data_received_at: String::new(),
            context_docs: Vec::new(),
            branch: String::new(),
            codebase_daemon_instance_id: String::new(),
            codebase_session_id: String::new(),
            agent_status: 0,
            last_activity: None,
            ssh_config_host: String::new(),
            target: None,
            managed_codebase: false,
            sandbox: false,
            session_role: String::new(),
            reads_host_paths: false,
            orchestration_mark: None,
            work_queue_id: String::new(),
            ..Default::default()
        };
        apply_session_list_status_to_proto(
            &tddy_workspace_bins::git_stub::git_program(),
            &tddy_fs_testing::disk_fs(),
            Some(tddy_coding_agent_specs::CodingAgentRegistry::builtin_cached()),
            session_dir,
            &mut proto,
        )
        .unwrap();
        assert_eq!(proto.workflow_goal, "acceptance-tests");
        assert_eq!(proto.workflow_state, "Red");
        assert_eq!(proto.agent, "claude");
        assert_eq!(proto.model, "sonnet-4");
        assert_ne!(proto.elapsed_display, "—");
    }

    #[test]
    fn apply_session_list_status_populates_branch_from_the_changeset() {
        // Given — a session whose changeset records the git branch it works on. The PR-Stack view
        // resolves the in-progress child session for a planned node by matching this against the
        // node's branch, so enrichment must surface it onto the proto entry.
        let dir = tempdir().unwrap();
        let session_dir = dir.path();
        fs::write(
            session_dir.join(tddy_core::SESSION_METADATA_FILENAME),
            r"session_id: branch-enrich-1
project_id: proj-1
created_at: '2026-07-01T10:00:00Z'
updated_at: '2026-07-01T12:00:00Z'
status: active
repo_path: /tmp/repo
pid: 0
",
        )
        .unwrap();
        fs::write(
            session_dir.join("changeset.yaml"),
            r"version: 1
branch: feature/auth/token-store
models: {}
sessions:
  - id: branch-enrich-1
    agent: claude
    tag: acceptance-tests
    created_at: '2026-07-01T10:00:00Z'
state:
  current: Red
  session_id: branch-enrich-1
  updated_at: '2026-07-01T12:00:00Z'
  history: []
",
        )
        .unwrap();

        let mut proto = ProtoSessionEntry {
            session_id: "branch-enrich-1".to_string(),
            ..Default::default()
        };

        // When
        apply_session_list_status_to_proto(
            &tddy_workspace_bins::git_stub::git_program(),
            &tddy_fs_testing::disk_fs(),
            Some(tddy_coding_agent_specs::CodingAgentRegistry::builtin_cached()),
            session_dir,
            &mut proto,
        )
        .unwrap();

        // Then
        assert_eq!(proto.branch, "feature/auth/token-store");
    }

    #[test]
    fn claude_cli_session_lists_the_branch_its_changeset_records() {
        // Given — a claude-cli session started from a project home with a new branch: the start
        // writes the branch it actually created (de-duplicated, so not the requested name) to the
        // changeset. Shape copied from a real session the bug was reported on.
        let dir = tempdir().unwrap();
        let session_dir = dir.path();
        fs::write(
            session_dir.join(tddy_core::SESSION_METADATA_FILENAME),
            r"session_id: cli-branch-1
project_id: proj-1
created_at: '2026-10-25T05:51:58Z'
updated_at: '2026-10-25T05:53:10Z'
status: active
repo_path: /tmp/worktrees/test-session-smoke-1
pid: 0
session_type: claude-cli
model: opus
activity_status: WaitingForInput
",
        )
        .unwrap();
        fs::write(
            session_dir.join("changeset.yaml"),
            r"version: 1
models: {}
sessions: []
state:
  current: Init
  updated_at: '2026-10-25T05:51:52Z'
  history: []
worktree: /tmp/worktrees/test-session-smoke-1
branch: test-session-smoke-1
workflow:
  branch_worktree_intent: new_branch_from_base
  new_branch_name: test-session-smoke
orchestrator_session_id: home-session-1
",
        )
        .unwrap();
        let mut proto = ProtoSessionEntry {
            session_id: "cli-branch-1".to_string(),
            ..Default::default()
        };

        // When
        apply_session_list_status_to_proto(
            &tddy_workspace_bins::git_stub::git_program(),
            &tddy_fs_testing::disk_fs(),
            Some(tddy_coding_agent_specs::CodingAgentRegistry::builtin_cached()),
            session_dir,
            &mut proto,
        )
        .unwrap();

        // Then
        assert_eq!(proto.branch, "test-session-smoke-1");
        assert_eq!(proto.agent, "claude-cli");
        assert_eq!(proto.model, "opus");
        assert_eq!(proto.activity_status, "WaitingForInput");
    }

    /// A CLI agent session listed with the orchestrator, and the recipe, its changeset records.
    fn a_cli_session_listed(session_type: &str, changeset_tail: &str) -> ProtoSessionEntry {
        let dir = tempdir().unwrap();
        let session_dir = dir.path();
        fs::write(
            session_dir.join(tddy_core::SESSION_METADATA_FILENAME),
            format!(
                "session_id: cli-orch-1\nproject_id: proj-1\ncreated_at: '2026-11-15T08:12:19Z'\nupdated_at: '2026-11-15T08:12:19Z'\nstatus: active\nrepo_path: null\npid: 0\nsession_type: {session_type}\nmodel: sonnet\n"
            ),
        )
        .unwrap();
        fs::write(
            session_dir.join("changeset.yaml"),
            format!(
                "version: 1\nmodels: {{}}\nsessions: []\nstate:\n  current: Init\n  updated_at: '2026-11-15T08:12:04Z'\n  history: []\n{changeset_tail}"
            ),
        )
        .unwrap();
        let mut proto = ProtoSessionEntry {
            session_id: "cli-orch-1".to_string(),
            ..Default::default()
        };
        apply_session_list_status_to_proto(
            &tddy_workspace_bins::git_stub::git_program(),
            &tddy_fs_testing::disk_fs(),
            Some(tddy_coding_agent_specs::CodingAgentRegistry::builtin_cached()),
            session_dir,
            &mut proto,
        )
        .unwrap();
        proto
    }

    #[test]
    fn claude_cli_session_lists_the_orchestrator_its_changeset_records() {
        // Given — a claude-cli session an orchestrator started (a split session's agent half has
        // exactly this changeset: its orchestrator and its codebase branch)
        // When
        let proto = a_cli_session_listed(
            "claude-cli",
            "branch: test-split-udoo-4\norchestrator_session_id: 01a16dc6-ab4c-7dc3-844e-baca4514f86e\n",
        );

        // Then
        assert_eq!(
            (
                proto.orchestrator_session_id.as_str(),
                proto.branch.as_str()
            ),
            ("01a16dc6-ab4c-7dc3-844e-baca4514f86e", "test-split-udoo-4")
        );
    }

    #[test]
    fn cursor_cli_session_lists_the_orchestrator_its_changeset_records() {
        // Given — a cursor-cli session spawned under a stack parent
        // When
        let proto = a_cli_session_listed("cursor-cli", "orchestrator_session_id: stack-parent-1\n");

        // Then
        assert_eq!(proto.orchestrator_session_id, "stack-parent-1");
    }

    #[test]
    fn cli_session_without_an_orchestrator_lists_none() {
        // Given — a claude-cli session nobody orchestrates
        // When
        let proto = a_cli_session_listed("claude-cli", "branch: feature/solo\n");

        // Then
        assert_eq!(proto.orchestrator_session_id, "");
    }

    /// **claude_cli_session_enrichment_uses_metadata_not_changeset**: when `.session.yaml` has
    /// `session_type = "claude-cli"` and no `changeset.yaml` is present,
    /// `session_list_status_from_session_dir` must return `agent = "claude-cli"` and
    /// `model` from metadata — not `all_placeholders()` dashes.
    #[test]
    fn claude_cli_session_enrichment_uses_metadata_not_changeset() {
        use tddy_core::SessionMetadata;
        let dir = tempdir().unwrap();
        let session_dir = dir.path().join("sess-claude-cli-enrich-1");
        fs::create_dir_all(&session_dir).unwrap();

        // Write .session.yaml with session_type and model — new fields, compile error until added.
        let metadata = SessionMetadata {
            owner_subject: None,
            display_name: None,
            effort: None,
            session_id: "sess-claude-cli-enrich-1".to_string(),
            project_id: "proj-x".to_string(),
            created_at: "2026-06-06T10:00:00Z".to_string(),
            updated_at: "2026-06-06T10:00:00Z".to_string(),
            status: "active".to_string(),
            repo_path: Some("/tmp/worktrees/claude-cli-abc".to_string()),
            pid: Some(12345),
            tool: None,
            livekit_room: None,
            pending_elicitation: false,
            previous_session_id: None,
            session_type: Some("claude-cli".to_string()),
            model: Some("claude-opus-4-8".to_string()),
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
        tddy_core::write_session_metadata_on(&tddy_fs_testing::DiskFs, &session_dir, &metadata)
            .unwrap();
        // Intentionally NO changeset.yaml — claude-cli sessions started without a worktree have none.

        let got = session_list_status_from_session_dir(
            &tddy_fs_testing::disk_fs(),
            Some(tddy_coding_agent_specs::CodingAgentRegistry::builtin_cached()),
            &session_dir,
        )
        .expect("enrichment must not error for claude-cli session without changeset");

        assert_eq!(
            got.agent, "claude-cli",
            "agent must be 'claude-cli' read from session_type metadata, not '—'"
        );
        assert_eq!(
            got.model, "claude-opus-4-8",
            "model must be read from .session.yaml model field, not '—'"
        );
        assert!(
            got.workflow_goal.is_empty() || got.workflow_goal == "—",
            "workflow_goal must be empty/dash for sessions without changeset; got: {}",
            got.workflow_goal
        );
        assert!(
            got.workflow_state.is_empty() || got.workflow_state == "—",
            "workflow_state must be empty/dash for sessions without changeset; got: {}",
            got.workflow_state
        );
    }

    /// `claude_cli_enrichment_surfaces_activity_status_from_metadata` — when `.session.yaml` has
    /// `activity_status = "WaitingForInput"` for a claude-cli session, the enrichment function
    /// must return that string in `SessionListStatusDisplay.activity_status`.
    #[test]
    fn claude_cli_enrichment_surfaces_activity_status_from_metadata() {
        use tddy_core::SessionMetadata;
        let dir = tempdir().unwrap();
        let session_dir = dir.path().join("sess-act-enrich-1");
        fs::create_dir_all(&session_dir).unwrap();

        let metadata = SessionMetadata {
            owner_subject: None,
            display_name: None,
            effort: None,
            session_id: "sess-act-enrich-1".to_string(),
            project_id: "proj-x".to_string(),
            created_at: "2026-06-13T10:00:00Z".to_string(),
            updated_at: "2026-06-13T10:05:00Z".to_string(),
            status: "active".to_string(),
            repo_path: Some("/tmp/worktrees/claude-cli-act".to_string()),
            pid: Some(11111),
            tool: None,
            livekit_room: None,
            pending_elicitation: false,
            previous_session_id: None,
            session_type: Some("claude-cli".to_string()),
            model: Some("claude-sonnet-4-6".to_string()),
            cursor_chat_id: None,
            harness_resume_token: None,
            activity_status: Some("WaitingForInput".to_string()),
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
        tddy_core::write_session_metadata_on(&tddy_fs_testing::DiskFs, &session_dir, &metadata)
            .unwrap();

        let got = session_list_status_from_session_dir(
            &tddy_fs_testing::disk_fs(),
            Some(tddy_coding_agent_specs::CodingAgentRegistry::builtin_cached()),
            &session_dir,
        )
        .expect("enrichment must not error");

        assert_eq!(
            got.activity_status, "WaitingForInput",
            "activity_status must be read from .session.yaml"
        );
        assert_eq!(got.agent, "claude-cli");
    }

    /// `claude_cli_enrichment_empty_activity_status_when_absent` — when `.session.yaml` has no
    /// `activity_status`, the enrichment must return an empty string (not an error or a dash).
    #[test]
    fn claude_cli_enrichment_empty_activity_status_when_absent() {
        use tddy_core::SessionMetadata;
        let dir = tempdir().unwrap();
        let session_dir = dir.path().join("sess-act-absent-1");
        fs::create_dir_all(&session_dir).unwrap();

        let metadata = SessionMetadata {
            owner_subject: None,
            display_name: None,
            effort: None,
            session_id: "sess-act-absent-1".to_string(),
            project_id: "proj-x".to_string(),
            created_at: "2026-06-13T10:00:00Z".to_string(),
            updated_at: "2026-06-13T10:00:00Z".to_string(),
            status: "active".to_string(),
            repo_path: Some("/tmp/wt".to_string()),
            pid: None,
            tool: None,
            livekit_room: None,
            pending_elicitation: false,
            previous_session_id: None,
            session_type: Some("claude-cli".to_string()),
            model: Some("claude-opus-4-8".to_string()),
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
        tddy_core::write_session_metadata_on(&tddy_fs_testing::DiskFs, &session_dir, &metadata)
            .unwrap();

        let got = session_list_status_from_session_dir(
            &tddy_fs_testing::disk_fs(),
            Some(tddy_coding_agent_specs::CodingAgentRegistry::builtin_cached()),
            &session_dir,
        )
        .expect("enrichment must not error");

        assert_eq!(
            got.activity_status, "",
            "activity_status must be empty string when absent in .session.yaml"
        );
    }

    /// `tool_session_enrichment_has_empty_activity_status` — tool/workflow sessions must always
    /// have `activity_status = ""` (never populated from changeset data).
    #[test]
    fn tool_session_enrichment_has_empty_activity_status() {
        let dir = tempdir().unwrap();
        let session_dir = dir.path().join("sess-tool-act-1");
        fs::create_dir_all(&session_dir).unwrap();

        // Write a standard tool session + changeset
        use tddy_core::SessionMetadata;
        let metadata = SessionMetadata {
            owner_subject: None,
            display_name: None,
            effort: None,
            session_id: "sess-tool-act-1".to_string(),
            project_id: "proj-t".to_string(),
            created_at: "2026-06-13T10:00:00Z".to_string(),
            updated_at: "2026-06-13T10:00:00Z".to_string(),
            status: "active".to_string(),
            repo_path: Some("/tmp/repo".to_string()),
            pid: Some(22222),
            tool: Some("tddy-coder".to_string()),
            livekit_room: None,
            pending_elicitation: false,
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
        tddy_core::write_session_metadata_on(&tddy_fs_testing::DiskFs, &session_dir, &metadata)
            .unwrap();

        std::fs::write(
            session_dir.join("changeset.yaml"),
            r"version: 1
models:
  acceptance-tests: sonnet-4
state:
  current: Red
  updated_at: '2026-06-13T10:00:00Z'
  history:
    - state: Red
      at: '2026-06-13T10:00:00Z'
sessions:
  - tag: acceptance-tests
    agent: claude
    session_id: sess-tool-act-1
",
        )
        .unwrap();

        let got = session_list_status_from_session_dir(
            &tddy_fs_testing::disk_fs(),
            Some(tddy_coding_agent_specs::CodingAgentRegistry::builtin_cached()),
            &session_dir,
        )
        .expect("enrichment must not error for tool session");

        assert_eq!(
            got.activity_status, "",
            "tool sessions must have empty activity_status"
        );
    }

    /// `apply_session_list_status_to_proto_sets_activity_status` — when a claude-cli session has
    /// `activity_status` in `.session.yaml`, `apply_session_list_status_to_proto` must copy it
    /// to `proto.activity_status`. Tool/changeset sessions must produce an empty string.
    /// `entry.activity_status`.
    #[test]
    fn apply_session_list_status_to_proto_sets_activity_status() {
        use tddy_core::SessionMetadata;
        let dir = tempdir().unwrap();
        let session_dir = dir.path().join("sess-proto-act-1");
        fs::create_dir_all(&session_dir).unwrap();

        let metadata = SessionMetadata {
            owner_subject: None,
            display_name: None,
            effort: None,
            session_id: "sess-proto-act-1".to_string(),
            project_id: "proj-z".to_string(),
            created_at: "2026-06-13T10:00:00Z".to_string(),
            updated_at: "2026-06-13T10:00:00Z".to_string(),
            status: "active".to_string(),
            repo_path: Some("/tmp/wt-proto".to_string()),
            pid: None,
            tool: None,
            livekit_room: None,
            pending_elicitation: false,
            previous_session_id: None,
            session_type: Some("claude-cli".to_string()),
            model: Some("claude-sonnet-4-6".to_string()),
            cursor_chat_id: None,
            harness_resume_token: None,
            activity_status: Some("Done".to_string()),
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
        tddy_core::write_session_metadata_on(&tddy_fs_testing::DiskFs, &session_dir, &metadata)
            .unwrap();

        let mut proto = ProtoSessionEntry {
            display_name: String::new(),
            session_id: "sess-proto-act-1".to_string(),
            created_at: String::new(),
            status: String::new(),
            repo_path: String::new(),
            pid: 0,
            is_active: false,
            project_id: String::new(),
            daemon_instance_id: String::new(),
            workflow_goal: String::new(),
            workflow_state: String::new(),
            elapsed_display: String::new(),
            agent: String::new(),
            model: String::new(),
            pending_elicitation: false,
            activity_status: String::new(),
            tool: String::new(),
            session_type: String::new(),
            updated_at: String::new(),
            livekit_room: String::new(),
            previous_session_id: String::new(),
            orchestrator_session_id: String::new(),
            recipe: String::new(),
            work_queue_json: String::new(),
            bytes_in: 0,
            bytes_out: 0,
            last_data_received_at: String::new(),
            context_docs: Vec::new(),
            branch: String::new(),
            codebase_daemon_instance_id: String::new(),
            codebase_session_id: String::new(),
            agent_status: 0,
            last_activity: None,
            ssh_config_host: String::new(),
            target: None,
            managed_codebase: false,
            sandbox: false,
            session_role: String::new(),
            reads_host_paths: false,
            orchestration_mark: None,
            work_queue_id: String::new(),
            ..Default::default()
        };
        apply_session_list_status_to_proto(
            &tddy_workspace_bins::git_stub::git_program(),
            &tddy_fs_testing::disk_fs(),
            Some(tddy_coding_agent_specs::CodingAgentRegistry::builtin_cached()),
            &session_dir,
            &mut proto,
        )
        .unwrap();
        assert_eq!(
            proto.activity_status, "Done",
            "activity_status must be propagated from .session.yaml into proto SessionEntry"
        );
        // agent field must also be populated for claude-cli
        assert_eq!(proto.agent, "claude-cli");
    }

    #[test]
    fn pending_elicitation_for_session_dir_reads_metadata_flag() {
        use tddy_core::SessionMetadata;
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
        tddy_core::write_session_metadata_on(&tddy_fs_testing::DiskFs, &session_dir, &metadata)
            .unwrap();
        assert!(
            crate::pending_elicitation::pending_elicitation_for_session_dir(
                &tddy_fs_testing::DiskFs,
                &session_dir
            ),
            "pending_elicitation in .session.yaml must map to the Connection list flag"
        );
    }

    // ---------------------------------------------------------------------------
    // Acceptance tests: orchestrator_session_id enrichment (Layer 2)
    // ---------------------------------------------------------------------------

    /// `enrichment_surfaces_orchestrator_session_id_from_changeset` — when a child session's
    /// `changeset.yaml` contains `orchestrator_session_id: "orch-sess-abc"`,
    /// `session_list_status_from_session_dir` must return that string in
    /// `SessionListStatusDisplay.orchestrator_session_id`.
    #[test]
    fn enrichment_surfaces_orchestrator_session_id_from_changeset() {
        let dir = tempdir().unwrap();
        let session_dir = dir.path();

        // A child session's .session.yaml (tool session type)
        fs::write(
            session_dir.join(tddy_core::SESSION_METADATA_FILENAME),
            r"session_id: child-sess-1
project_id: proj-stack-1
created_at: '2026-06-26T10:00:00Z'
updated_at: '2026-06-26T10:05:00Z'
status: active
repo_path: /tmp/repo
pid: 99
",
        )
        .unwrap();

        // Child's changeset.yaml has orchestrator_session_id set
        fs::write(
            session_dir.join("changeset.yaml"),
            r"version: 1
models:
  tdd: opus
sessions:
  - id: child-sess-1
    agent: claude
    tag: tdd
    created_at: '2026-06-26T10:00:00Z'
state:
  current: Green
  session_id: child-sess-1
  updated_at: '2026-06-26T10:05:00Z'
  history:
    - state: Init
      at: '2026-06-26T10:00:00Z'
    - state: Green
      at: '2026-06-26T10:05:00Z'
orchestrator_session_id: orch-sess-abc
",
        )
        .unwrap();

        // When
        let got = session_list_status_from_session_dir(
            &tddy_fs_testing::disk_fs(),
            Some(tddy_coding_agent_specs::CodingAgentRegistry::builtin_cached()),
            session_dir,
        )
        .expect("enrichment must not error for child session with orchestrator_session_id");

        // Then — the orchestrator back-reference is surfaced
        assert_eq!(
            got.orchestrator_session_id, "orch-sess-abc",
            "orchestrator_session_id must be read from changeset.yaml and surfaced in SessionListStatusDisplay"
        );
    }

    /// `enrichment_orchestrator_session_id_empty_when_absent` — when a session's
    /// `changeset.yaml` has no `orchestrator_session_id` field (a normal non-child session),
    /// the enrichment must return an empty string for `orchestrator_session_id`.
    #[test]
    fn enrichment_orchestrator_session_id_empty_when_absent() {
        let dir = tempdir().unwrap();
        let session_dir = dir.path();

        fs::write(
            session_dir.join(tddy_core::SESSION_METADATA_FILENAME),
            r"session_id: regular-sess-1
project_id: proj-regular
created_at: '2026-06-26T10:00:00Z'
updated_at: '2026-06-26T10:05:00Z'
status: active
repo_path: /tmp/repo
pid: 99
",
        )
        .unwrap();

        // No orchestrator_session_id in changeset
        fs::write(
            session_dir.join("changeset.yaml"),
            r"version: 1
models:
  tdd: opus
sessions:
  - id: regular-sess-1
    agent: claude
    tag: tdd
    created_at: '2026-06-26T10:00:00Z'
state:
  current: Red
  session_id: regular-sess-1
  updated_at: '2026-06-26T10:05:00Z'
  history:
    - state: Red
      at: '2026-06-26T10:05:00Z'
",
        )
        .unwrap();

        // When
        let got = session_list_status_from_session_dir(
            &tddy_fs_testing::disk_fs(),
            Some(tddy_coding_agent_specs::CodingAgentRegistry::builtin_cached()),
            session_dir,
        )
        .expect("enrichment must not error for regular session");

        // Then — orchestrator_session_id must be empty string
        assert_eq!(
            got.orchestrator_session_id, "",
            "orchestrator_session_id must be empty for sessions without the field"
        );
    }

    /// `apply_orchestrator_session_id_to_proto_sets_field` — when `apply_session_list_status_to_proto`
    /// enriches a child session, the `orchestrator_session_id` must be copied into the proto
    /// `SessionEntry` field 21.
    #[test]
    fn apply_orchestrator_session_id_to_proto_sets_field() {
        use tddy_service::proto::session::SessionEntry as ProtoSessionEntry;

        let dir = tempdir().unwrap();
        let session_dir = dir.path();

        fs::write(
            session_dir.join(tddy_core::SESSION_METADATA_FILENAME),
            r"session_id: child-proto-sess-1
project_id: proj-proto-stack
created_at: '2026-06-26T10:00:00Z'
updated_at: '2026-06-26T10:05:00Z'
status: active
repo_path: /tmp/repo
pid: 99
",
        )
        .unwrap();

        fs::write(
            session_dir.join("changeset.yaml"),
            r"version: 1
models:
  tdd: opus
sessions:
  - id: child-proto-sess-1
    agent: claude
    tag: tdd
    created_at: '2026-06-26T10:00:00Z'
state:
  current: Green
  session_id: child-proto-sess-1
  updated_at: '2026-06-26T10:05:00Z'
  history:
    - state: Green
      at: '2026-06-26T10:05:00Z'
orchestrator_session_id: orch-sess-proto-xyz
",
        )
        .unwrap();

        let mut proto = ProtoSessionEntry {
            session_id: "child-proto-sess-1".to_string(),
            ..Default::default()
        };
        apply_session_list_status_to_proto(
            &tddy_workspace_bins::git_stub::git_program(),
            &tddy_fs_testing::disk_fs(),
            Some(tddy_coding_agent_specs::CodingAgentRegistry::builtin_cached()),
            session_dir,
            &mut proto,
        )
        .expect("apply must not error");

        assert_eq!(
            proto.orchestrator_session_id, "orch-sess-proto-xyz",
            "orchestrator_session_id from changeset must be copied into proto SessionEntry field 21"
        );
    }

    // ---------------------------------------------------------------------------
    // Acceptance tests: recipe enrichment (Layer 2)
    // ---------------------------------------------------------------------------

    /// `enrichment_surfaces_recipe_from_changeset` — when a session's `changeset.yaml` contains
    /// `recipe: "orchestrate-pr-stack"`, `session_list_status_from_session_dir` must return that
    /// string in `SessionListStatusDisplay.recipe`.
    #[test]
    fn enrichment_surfaces_recipe_from_changeset() {
        let dir = tempdir().unwrap();
        let session_dir = dir.path();

        fs::write(
            session_dir.join(tddy_core::SESSION_METADATA_FILENAME),
            r"session_id: orch-sess-recipe-1
project_id: proj-stack-recipe
created_at: '2026-07-01T10:00:00Z'
updated_at: '2026-07-01T10:05:00Z'
status: active
repo_path: /tmp/repo
pid: 42
",
        )
        .unwrap();

        // Orchestrator session changeset with recipe set
        fs::write(
            session_dir.join("changeset.yaml"),
            r"version: 1
models:
  tdd: opus
sessions:
  - id: orch-sess-recipe-1
    agent: claude
    tag: tdd
    created_at: '2026-07-01T10:00:00Z'
state:
  current: Green
  session_id: orch-sess-recipe-1
  updated_at: '2026-07-01T10:05:00Z'
  history:
    - state: Init
      at: '2026-07-01T10:00:00Z'
    - state: Green
      at: '2026-07-01T10:05:00Z'
recipe: orchestrate-pr-stack
",
        )
        .unwrap();

        // When
        let got = session_list_status_from_session_dir(
            &tddy_fs_testing::disk_fs(),
            Some(tddy_coding_agent_specs::CodingAgentRegistry::builtin_cached()),
            session_dir,
        )
        .expect("enrichment must not error for orchestrator session with recipe");

        // Then — the recipe is surfaced in the display struct
        assert_eq!(
            got.recipe, "orchestrate-pr-stack",
            "recipe must be read from changeset.yaml and surfaced in SessionListStatusDisplay"
        );
    }

    /// `enrichment_recipe_empty_when_absent` — when a session's `changeset.yaml` has no `recipe`
    /// field, the enrichment must return an empty string (not None or an error).
    #[test]
    fn enrichment_recipe_empty_when_absent() {
        let dir = tempdir().unwrap();
        let session_dir = dir.path();

        fs::write(
            session_dir.join(tddy_core::SESSION_METADATA_FILENAME),
            r"session_id: plain-sess-no-recipe
project_id: proj-plain
created_at: '2026-07-01T10:00:00Z'
updated_at: '2026-07-01T10:05:00Z'
status: active
repo_path: /tmp/repo
pid: 99
",
        )
        .unwrap();

        // Changeset without recipe field
        fs::write(
            session_dir.join("changeset.yaml"),
            r"version: 1
models:
  tdd: opus
sessions:
  - id: plain-sess-no-recipe
    agent: claude
    tag: tdd
    created_at: '2026-07-01T10:00:00Z'
state:
  current: Red
  session_id: plain-sess-no-recipe
  updated_at: '2026-07-01T10:05:00Z'
  history:
    - state: Red
      at: '2026-07-01T10:05:00Z'
",
        )
        .unwrap();

        // When
        let got = session_list_status_from_session_dir(
            &tddy_fs_testing::disk_fs(),
            Some(tddy_coding_agent_specs::CodingAgentRegistry::builtin_cached()),
            session_dir,
        )
        .expect("enrichment must not error for session without recipe");

        // Then — recipe is empty string for sessions that don't specify one
        assert_eq!(
            got.recipe, "",
            "recipe must be empty string when absent from changeset.yaml"
        );
    }

    /// `enrichment_surfaces_recipe_before_the_sessions_own_row_exists` — a freshly created
    /// `pr-stack` session sits at `state: Init` with an empty `changeset.sessions` list (no goal
    /// has run yet to add its own row), but `changeset.recipe` is already set. The recipe is a
    /// changeset-level field, not a session-row field, so it must still surface — otherwise the
    /// web UI's per-workflow view routing (which keys off `SessionEntry.recipe`) falls back to
    /// the generic terminal for every brand-new pr-stack session.
    #[test]
    fn enrichment_surfaces_recipe_before_the_sessions_own_row_exists() {
        let dir = tempdir().unwrap();
        let session_dir = dir.path();

        fs::write(
            session_dir.join(tddy_core::SESSION_METADATA_FILENAME),
            r"session_id: fresh-pr-stack-sess
project_id: proj-fresh-pr-stack
created_at: '2026-07-01T23:05:00Z'
updated_at: '2026-07-01T23:05:00Z'
status: active
repo_path: /tmp/repo
pid: 123
",
        )
        .unwrap();

        // Given — Init state, no session rows yet, but recipe already set (matches a real
        // freshly-created pr-stack session before any chat turn starts the workflow)
        fs::write(
            session_dir.join("changeset.yaml"),
            r"version: 1
models: {}
sessions: []
state:
  current: Init
  updated_at: '2026-07-01T23:05:36Z'
  history:
    - state: Init
      at: '2026-07-01T23:05:36Z'
recipe: pr-stack
",
        )
        .unwrap();

        // When
        let got = session_list_status_from_session_dir(
            &tddy_fs_testing::disk_fs(),
            Some(tddy_coding_agent_specs::CodingAgentRegistry::builtin_cached()),
            session_dir,
        )
        .expect("enrichment must not error for a fresh session with no session rows yet");

        // Then — recipe surfaces even though the session's own row hasn't been added yet
        assert_eq!(
            got.recipe, "pr-stack",
            "recipe must be read from changeset.yaml even when the session's own row is absent \
             from changeset.sessions"
        );
    }

    /// `apply_recipe_to_proto_sets_field` — when `apply_session_list_status_to_proto` enriches a
    /// session, the `recipe` must be copied into proto `SessionEntry` field 22.
    #[test]
    fn apply_recipe_to_proto_sets_field() {
        use tddy_service::proto::session::SessionEntry as ProtoSessionEntry;

        let dir = tempdir().unwrap();
        let session_dir = dir.path();

        fs::write(
            session_dir.join(tddy_core::SESSION_METADATA_FILENAME),
            r"session_id: orch-proto-recipe-sess
project_id: proj-proto-recipe
created_at: '2026-07-01T10:00:00Z'
updated_at: '2026-07-01T10:05:00Z'
status: active
repo_path: /tmp/repo
pid: 77
",
        )
        .unwrap();

        fs::write(
            session_dir.join("changeset.yaml"),
            r"version: 1
models:
  tdd: opus
sessions:
  - id: orch-proto-recipe-sess
    agent: claude
    tag: tdd
    created_at: '2026-07-01T10:00:00Z'
state:
  current: Green
  session_id: orch-proto-recipe-sess
  updated_at: '2026-07-01T10:05:00Z'
  history:
    - state: Green
      at: '2026-07-01T10:05:00Z'
recipe: plan-pr-stack
",
        )
        .unwrap();

        let mut proto = ProtoSessionEntry {
            session_id: "orch-proto-recipe-sess".to_string(),
            ..Default::default()
        };
        apply_session_list_status_to_proto(
            &tddy_workspace_bins::git_stub::git_program(),
            &tddy_fs_testing::disk_fs(),
            Some(tddy_coding_agent_specs::CodingAgentRegistry::builtin_cached()),
            session_dir,
            &mut proto,
        )
        .expect("apply must not error");

        assert_eq!(
            proto.recipe, "plan-pr-stack",
            "recipe from changeset must be copied into proto SessionEntry field 22"
        );
    }

    // ---------------------------------------------------------------------------
    // Acceptance tests: context_docs enrichment (Milestone C)
    // ---------------------------------------------------------------------------

    /// `apply_context_docs_to_proto_lists_the_recipe_manifest_docs` — a pr-stack session whose
    /// `changeset.yaml` names the recipe and whose `artifacts/` holds `exploration.md` must have
    /// that doc surfaced on the proto `SessionEntry.context_docs` list (new repeated field), so the
    /// web Docs tab and child "Start session" prompts can reference it.
    #[test]
    fn apply_context_docs_to_proto_lists_the_recipe_manifest_docs() {
        let dir = tempdir().unwrap();
        let session_dir = dir.path();

        fs::write(
            session_dir.join(tddy_core::SESSION_METADATA_FILENAME),
            r"session_id: ctx-docs-sess
project_id: proj-ctx-docs
created_at: '2026-07-01T10:00:00Z'
updated_at: '2026-07-01T10:05:00Z'
status: active
repo_path: /tmp/repo
pid: 88
",
        )
        .unwrap();

        fs::write(
            session_dir.join("changeset.yaml"),
            r"version: 1
models: {}
sessions: []
state:
  current: Init
  updated_at: '2026-07-01T10:05:00Z'
  history:
    - state: Init
      at: '2026-07-01T10:05:00Z'
recipe: bugfix
",
        )
        .unwrap();

        let artifacts = session_dir.join("artifacts");
        fs::create_dir_all(&artifacts).unwrap();
        fs::write(
            artifacts.join("exploration.md"),
            "# Exploration\n- src/lib.rs:1\n",
        )
        .unwrap();

        // When
        let mut proto = ProtoSessionEntry {
            session_id: "ctx-docs-sess".to_string(),
            ..Default::default()
        };
        apply_session_list_status_to_proto(
            &tddy_workspace_bins::git_stub::git_program(),
            &tddy_fs_testing::disk_fs(),
            Some(tddy_coding_agent_specs::CodingAgentRegistry::builtin_cached()),
            session_dir,
            &mut proto,
        )
        .expect("apply must not error");

        // Then — the exploration context doc is surfaced on the proto row with its basename and
        // on-disk existence
        let exploration = proto
            .context_docs
            .iter()
            .find(|d| d.key == "exploration")
            .expect("a bugfix SessionEntry must carry the exploration context doc");
        assert_eq!(
            exploration.basename, "exploration.md",
            "context doc basename must be surfaced"
        );
        assert!(
            exploration.exists,
            "exploration.md is on disk, so its context doc must report exists=true"
        );
    }

    // ---------------------------------------------------------------------------
    // Acceptance tests: attachments on context_docs
    // ---------------------------------------------------------------------------

    use tddy_service::proto::session::{
        SessionContextDoc as ProtoContextDoc, SessionContextDocKind,
    };
    use tddy_session_files::session_attachments::copy_attachment_into_session_on;
    use tddy_session_files::session_context_docs::ATTACHMENT_DOC_DESCRIPTION;
    use tddy_workflow::session_attachments_root;
    use tempfile::TempDir;

    /// A session directory on disk — `.session.yaml`, `changeset.yaml`, `artifacts/` — plus a
    /// separate directory holding the source files an attachment is copied from. Attachments are
    /// written through the production store, so no test fabricates the attachments layout by hand.
    struct SessionUnderTest {
        dir: TempDir,
        sources: TempDir,
    }

    const ATTACH_SESSION_ID: &str = "attach-sess";

    /// A session whose `changeset.yaml` names `recipe`.
    fn a_session_with_recipe(recipe: &str) -> SessionUnderTest {
        a_session_with_changeset_recipe_line(&format!("recipe: {recipe}\n"))
    }

    /// A session whose `changeset.yaml` carries no `recipe` field at all.
    fn a_session_without_a_recipe() -> SessionUnderTest {
        a_session_with_changeset_recipe_line("")
    }

    fn a_session_with_changeset_recipe_line(recipe_line: &str) -> SessionUnderTest {
        let session = SessionUnderTest {
            dir: tempdir().unwrap(),
            sources: tempdir().unwrap(),
        };
        let dir = session.dir.path();
        fs::write(
            dir.join(tddy_core::SESSION_METADATA_FILENAME),
            format!(
                r"session_id: {ATTACH_SESSION_ID}
project_id: proj-attach
created_at: '2026-07-20T10:00:00Z'
updated_at: '2026-07-20T10:05:00Z'
status: active
repo_path: /tmp/repo
pid: 91
"
            ),
        )
        .unwrap();
        fs::write(
            dir.join("changeset.yaml"),
            format!(
                r"version: 1
models: {{}}
sessions: []
state:
  current: Init
  updated_at: '2026-07-20T10:05:00Z'
  history:
    - state: Init
      at: '2026-07-20T10:05:00Z'
{recipe_line}"
            ),
        )
        .unwrap();
        fs::create_dir_all(dir.join("artifacts")).unwrap();
        session
    }

    impl SessionUnderTest {
        fn path(&self) -> &Path {
            self.dir.path()
        }

        /// Writes a recipe-owned artifact straight into `artifacts/`, as a recipe writer does.
        fn with_manifest_artifact(self, basename: &str, contents: &str) -> Self {
            fs::write(self.path().join("artifacts").join(basename), contents).unwrap();
            self
        }

        /// Attaches a document through the production store.
        fn with_attachment(self, basename: &str, contents: &str) -> Self {
            let source = self.sources.path().join(basename);
            fs::write(&source, contents).unwrap();
            copy_attachment_into_session_on(
                &tddy_fs_testing::DiskFs,
                self.path(),
                &source,
                basename,
            )
            .expect("attaching a document must succeed");
            self
        }

        /// Runs list enrichment over the session and returns the populated proto row.
        fn enriched_entry(&self) -> ProtoSessionEntry {
            let mut entry = ProtoSessionEntry {
                session_id: ATTACH_SESSION_ID.to_string(),
                ..Default::default()
            };
            apply_session_list_status_to_proto(
                &tddy_workspace_bins::git_stub::git_program(),
                &tddy_fs_testing::disk_fs(),
                Some(tddy_coding_agent_specs::CodingAgentRegistry::builtin_cached()),
                self.path(),
                &mut entry,
            )
            .expect("enrichment must not error");
            entry
        }
    }

    /// The one context-doc row with this `kind` and `basename`, failing with the full list otherwise.
    fn context_doc<'a>(
        entry: &'a ProtoSessionEntry,
        kind: SessionContextDocKind,
        basename: &str,
    ) -> &'a ProtoContextDoc {
        entry
            .context_docs
            .iter()
            .find(|d| d.kind == kind as i32 && d.basename == basename)
            .unwrap_or_else(|| {
                panic!(
                    "expected a {kind:?} context doc named {basename:?}, got {:?}",
                    context_doc_kinds_and_basenames(entry)
                )
            })
    }

    /// `(kind, basename)` for every context-doc row, in the order the wire carries them.
    fn context_doc_kinds_and_basenames(
        entry: &ProtoSessionEntry,
    ) -> Vec<(SessionContextDocKind, String)> {
        entry
            .context_docs
            .iter()
            .map(|d| {
                let kind = SessionContextDocKind::try_from(d.kind).unwrap_or_else(|_| {
                    panic!(
                        "context doc {:?} carries an unknown kind value {}",
                        d.basename, d.kind
                    )
                });
                (kind, d.basename.clone())
            })
            .collect()
    }

    trait ProtoContextDocAssertions {
        fn assert_path(&self, expected: &Path) -> &Self;
        fn assert_size_bytes(&self, expected: u64) -> &Self;
        fn assert_exists(&self, expected: bool) -> &Self;
        fn assert_description(&self, expected: &str) -> &Self;
    }

    impl ProtoContextDocAssertions for ProtoContextDoc {
        fn assert_path(&self, expected: &Path) -> &Self {
            assert_eq!(
                self.path,
                expected.to_string_lossy(),
                "context doc {:?} path",
                self.basename
            );
            self
        }

        fn assert_size_bytes(&self, expected: u64) -> &Self {
            assert_eq!(
                self.size_bytes, expected,
                "context doc {:?} size_bytes",
                self.basename
            );
            self
        }

        fn assert_exists(&self, expected: bool) -> &Self {
            assert_eq!(
                self.exists, expected,
                "context doc {:?} on-disk existence",
                self.basename
            );
            self
        }

        fn assert_description(&self, expected: &str) -> &Self {
            assert_eq!(
                self.description, expected,
                "context doc {:?} description",
                self.basename
            );
            self
        }
    }

    #[test]
    fn an_attachment_copied_into_a_session_surfaces_on_the_proto_entry_with_the_attachment_kind() {
        // Given — a bugfix session with one attached document
        let session =
            a_session_with_recipe("bugfix").with_attachment("requirements.md", "# Requirements\n");

        // When — list enrichment builds the proto row the web reads
        let entry = session.enriched_entry();

        // Then — the attachment is listed with its stored path, byte size, and a description
        context_doc(&entry, SessionContextDocKind::Attachment, "requirements.md")
            .assert_path(&session_attachments_root(session.path()).join("requirements.md"))
            .assert_size_bytes("# Requirements\n".len() as u64)
            .assert_exists(true)
            .assert_description(ATTACHMENT_DOC_DESCRIPTION);
    }

    #[test]
    fn manifest_context_docs_keep_the_manifest_kind_when_the_session_also_has_attachments() {
        // Given — a bugfix session holding the recipe's exploration doc and one attachment
        let session = a_session_with_recipe("bugfix")
            .with_manifest_artifact("exploration.md", "# Exploration\n")
            .with_attachment("notes.md", "later\n");

        // When
        let entry = session.enriched_entry();

        // Then — the recipe's docs keep MANIFEST and come first in manifest order; the attachment follows
        assert_eq!(
            context_doc_kinds_and_basenames(&entry),
            vec![
                (SessionContextDocKind::Manifest, "fix-plan.md".to_string()),
                (
                    SessionContextDocKind::Manifest,
                    "exploration.md".to_string()
                ),
                (SessionContextDocKind::Attachment, "notes.md".to_string()),
            ],
            "recipe-owned docs must stay MANIFEST and precede attachments"
        );
    }

    #[test]
    fn an_attachment_named_like_a_recipe_artifact_does_not_replace_the_manifest_row() {
        // Given — the recipe's own exploration.md and an attachment that happens to share its name
        let session = a_session_with_recipe("bugfix")
            .with_manifest_artifact("exploration.md", "# Recipe exploration\n")
            .with_attachment("exploration.md", "# My notes\n");

        // When
        let entry = session.enriched_entry();

        // Then — two rows survive: the recipe's file under artifacts/, the attachment under attachments/
        context_doc(&entry, SessionContextDocKind::Manifest, "exploration.md")
            .assert_path(&session.path().join("artifacts").join("exploration.md"))
            .assert_size_bytes("# Recipe exploration\n".len() as u64);
        context_doc(&entry, SessionContextDocKind::Attachment, "exploration.md")
            .assert_path(&session_attachments_root(session.path()).join("exploration.md"))
            .assert_size_bytes("# My notes\n".len() as u64);
    }

    #[test]
    fn a_session_with_no_recipe_still_surfaces_its_attachments_on_the_proto_entry() {
        // Given — a session whose changeset names no recipe, with one attached document
        let session = a_session_without_a_recipe().with_attachment("spec.pdf", "%PDF-1.4\n");

        // When
        let entry = session.enriched_entry();

        // Then — the manifest half is empty, and the attachment is listed regardless
        assert_eq!(
            context_doc_kinds_and_basenames(&entry),
            vec![(SessionContextDocKind::Attachment, "spec.pdf".to_string())],
            "attachments must not depend on recipe resolution"
        );
    }

    #[test]
    fn a_session_with_an_unknown_recipe_still_surfaces_its_attachments_on_the_proto_entry() {
        // Given — a session whose changeset names an unknown recipe, with one attached document
        let session =
            a_session_with_recipe("not-a-real-recipe").with_attachment("spec.pdf", "%PDF-1.4\n");

        // When
        let entry = session.enriched_entry();

        // Then — the manifest half is empty, and the attachment is listed regardless
        assert_eq!(
            context_doc_kinds_and_basenames(&entry),
            vec![(SessionContextDocKind::Attachment, "spec.pdf".to_string())],
            "attachments must not depend on recipe resolution"
        );
    }

    // ---------------------------------------------------------------------------
    // Acceptance tests: work_queue_json enrichment
    // ---------------------------------------------------------------------------

    /// `enrichment_surfaces_stack_plan_json_from_changeset` — when an orchestrator session's
    /// `changeset.yaml` contains a `stack` field, `session_list_status_from_session_dir` must
    /// return its JSON serialization in `SessionListStatusDisplay.work_queue_json`.
    #[test]
    fn enrichment_surfaces_stack_plan_json_from_changeset() {
        let dir = tempdir().unwrap();
        let session_dir = dir.path().join("sessions").join("orch-sess-stack-1");
        let session_dir = session_dir.as_path();
        fs::create_dir_all(session_dir).unwrap();
        let _queue = a_queue_owned_by(
            dir.path(),
            "proj-stack-json",
            "orch-sess-stack-1",
            tddy_core::changeset::WorkQueue {
                version: 1,
                nodes: vec![tddy_core::changeset::WorkItem {
                    node_id: "n1".to_string(),
                    title: "Add token store".to_string(),
                    ..Default::default()
                }],
                ..Default::default()
            },
        );

        fs::write(
            session_dir.join(tddy_core::SESSION_METADATA_FILENAME),
            r"session_id: orch-sess-stack-1
project_id: proj-stack-json
created_at: '2026-07-01T10:00:00Z'
updated_at: '2026-07-01T10:05:00Z'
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
  tdd: opus
sessions:
  - id: orch-sess-stack-1
    agent: claude
    tag: tdd
    created_at: '2026-07-01T10:00:00Z'
state:
  current: Green
  session_id: orch-sess-stack-1
  updated_at: '2026-07-01T10:05:00Z'
  history:
    - state: Green
      at: '2026-07-01T10:05:00Z'
recipe: pr-stack
",
        )
        .unwrap();

        // When
        let got = session_list_status_from_session_dir(
            &tddy_fs_testing::disk_fs(),
            Some(tddy_coding_agent_specs::CodingAgentRegistry::builtin_cached()),
            session_dir,
        )
        .expect("enrichment must not error for orchestrator session with stack");

        // Then — work_queue_json is a JSON serialization of the WorkQueue, not the raw YAML
        assert!(
            !got.work_queue_json.is_empty(),
            "work_queue_json must not be empty"
        );
        let parsed: serde_json::Value =
            serde_json::from_str(&got.work_queue_json).expect("work_queue_json must be valid JSON");
        assert_eq!(parsed["nodes"][0]["node_id"], "n1");
        assert_eq!(parsed["nodes"][0]["title"], "Add token store");
    }

    /// `enrichment_stack_plan_json_empty_when_stack_absent` — when `Changeset.stack` is `None`,
    /// `work_queue_json` must be an empty string (not `"null"` or an error).
    #[test]
    fn enrichment_stack_plan_json_empty_when_stack_absent() {
        let dir = tempdir().unwrap();
        let session_dir = dir.path();

        fs::write(
            session_dir.join(tddy_core::SESSION_METADATA_FILENAME),
            r"session_id: child-sess-no-stack
project_id: proj-no-stack
created_at: '2026-07-01T10:00:00Z'
updated_at: '2026-07-01T10:05:00Z'
status: active
repo_path: /tmp/repo
pid: 99
",
        )
        .unwrap();

        fs::write(
            session_dir.join("changeset.yaml"),
            r"version: 1
models:
  tdd: opus
sessions:
  - id: child-sess-no-stack
    agent: claude
    tag: tdd
    created_at: '2026-07-01T10:00:00Z'
state:
  current: Red
  session_id: child-sess-no-stack
  updated_at: '2026-07-01T10:05:00Z'
  history:
    - state: Red
      at: '2026-07-01T10:05:00Z'
",
        )
        .unwrap();

        // When
        let got = session_list_status_from_session_dir(
            &tddy_fs_testing::disk_fs(),
            Some(tddy_coding_agent_specs::CodingAgentRegistry::builtin_cached()),
            session_dir,
        )
        .expect("enrichment must not error for session without stack");

        // Then
        assert_eq!(
            got.work_queue_json, "",
            "work_queue_json must be empty string when Changeset.stack is None"
        );
    }

    /// Give `session_id` a work queue holding `queue` (`#workqueue` 5/14) and read it back as the
    /// store addresses it.
    fn a_queue_owned_by(
        dir: &Path,
        project_id: &str,
        session_id: &str,
        queue: tddy_core::changeset::WorkQueue,
    ) -> tddy_core::work_queue_store::WorkQueueRecord {
        let session_dir = dir.join("sessions").join(session_id);
        fs::create_dir_all(&session_dir).unwrap();
        let queues = tddy_core::session_work_queue::SessionWorkQueues::with_fs(
            dir.join("sessions"),
            std::sync::Arc::new(tddy_fs_testing::DiskFs),
        );
        queues
            .create_for_session(session_id, project_id, 0)
            .unwrap();
        queues.update(session_id, |q| *q = queue).unwrap();
        tddy_core::work_queue_store::WorkQueueStore::with_fs(
            dir,
            std::sync::Arc::new(tddy_fs_testing::DiskFs),
        )
        .read(project_id, session_id)
        .unwrap()
    }

    /// A session of project `proj-stack-id` in `<dir>/sessions/<session_id>`, owning no queue.
    fn a_session_naming_a_stack(dir: &Path, session_id: &str) -> std::path::PathBuf {
        let session_dir = dir.join("sessions").join(session_id);
        fs::create_dir_all(&session_dir).unwrap();
        fs::write(
            session_dir.join(tddy_core::SESSION_METADATA_FILENAME),
            format!(
                "session_id: {session_id}\nproject_id: proj-stack-id\ncreated_at: '2026-11-14T10:00:00Z'\nupdated_at: '2026-11-14T10:05:00Z'\nstatus: active\nrepo_path: /tmp/repo\npid: 42\n"
            ),
        )
        .unwrap();
        tddy_core::changeset::write_changeset_on(
            &tddy_fs_testing::DiskFs,
            &session_dir,
            &tddy_core::changeset::Changeset::default(),
        )
        .unwrap();
        session_dir
    }

    /// `SessionEntry.queue_id` names the stack the session's changeset names — the half of the
    /// stack's address a `SessionEntry` did not carry (`#orchestrators` 9/11).
    #[test]
    fn apply_session_list_status_names_the_stack_the_changeset_references() {
        // Given
        let dir = tempdir().unwrap();
        let record = a_queue_owned_by(
            dir.path(),
            "proj-stack-id",
            "orch-names-a-stack",
            tddy_core::changeset::WorkQueue::default(),
        );
        let session_dir = a_session_naming_a_stack(dir.path(), "orch-names-a-stack");
        let mut entry = ProtoSessionEntry {
            session_id: "orch-names-a-stack".to_string(),
            ..ProtoSessionEntry::default()
        };

        // When
        apply_session_list_status_to_proto(
            &tddy_workspace_bins::git_stub::git_program(),
            &tddy_fs_testing::disk_fs(),
            Some(tddy_coding_agent_specs::CodingAgentRegistry::builtin_cached()),
            &session_dir,
            &mut entry,
        )
        .unwrap();

        // Then
        assert_eq!(entry.work_queue_id, record.queue_id);
    }

    /// A session whose changeset names no stack lists an empty `queue_id`.
    #[test]
    fn apply_session_list_status_leaves_the_stack_id_empty_without_a_stack() {
        // Given
        let dir = tempdir().unwrap();
        let session_dir = a_session_naming_a_stack(dir.path(), "plain-session");
        let mut entry = ProtoSessionEntry {
            session_id: "plain-session".to_string(),
            work_queue_id: "left-over-from-a-previous-listing".to_string(),
            ..ProtoSessionEntry::default()
        };

        // When
        apply_session_list_status_to_proto(
            &tddy_workspace_bins::git_stub::git_program(),
            &tddy_fs_testing::disk_fs(),
            Some(tddy_coding_agent_specs::CodingAgentRegistry::builtin_cached()),
            &session_dir,
            &mut entry,
        )
        .unwrap();

        // Then
        assert_eq!(entry.work_queue_id, "");
    }

    /// `apply_stack_plan_json_to_proto_sets_field` — `apply_session_list_status_to_proto` must
    /// copy `work_queue_json` into proto `SessionEntry` field 23.
    #[test]
    fn apply_stack_plan_json_to_proto_sets_field() {
        use tddy_service::proto::session::SessionEntry as ProtoSessionEntry;

        let dir = tempdir().unwrap();
        let session_dir = dir.path().join("sessions").join("orch-proto-stack-sess");
        let session_dir = session_dir.as_path();
        fs::create_dir_all(session_dir).unwrap();
        let _queue = a_queue_owned_by(
            dir.path(),
            "proj-proto-stack",
            "orch-proto-stack-sess",
            tddy_core::changeset::WorkQueue {
                version: 1,
                nodes: vec![tddy_core::changeset::WorkItem {
                    node_id: "n1".to_string(),
                    title: "Root PR".to_string(),
                    ..Default::default()
                }],
                ..Default::default()
            },
        );

        fs::write(
            session_dir.join(tddy_core::SESSION_METADATA_FILENAME),
            r"session_id: orch-proto-stack-sess
project_id: proj-proto-stack
created_at: '2026-07-01T10:00:00Z'
updated_at: '2026-07-01T10:05:00Z'
status: active
repo_path: /tmp/repo
pid: 77
",
        )
        .unwrap();

        fs::write(
            session_dir.join("changeset.yaml"),
            r"version: 1
models:
  tdd: opus
sessions:
  - id: orch-proto-stack-sess
    agent: claude
    tag: tdd
    created_at: '2026-07-01T10:00:00Z'
state:
  current: Green
  session_id: orch-proto-stack-sess
  updated_at: '2026-07-01T10:05:00Z'
  history:
    - state: Green
      at: '2026-07-01T10:05:00Z'
recipe: pr-stack
",
        )
        .unwrap();

        let mut proto = ProtoSessionEntry {
            session_id: "orch-proto-stack-sess".to_string(),
            ..Default::default()
        };
        apply_session_list_status_to_proto(
            &tddy_workspace_bins::git_stub::git_program(),
            &tddy_fs_testing::disk_fs(),
            Some(tddy_coding_agent_specs::CodingAgentRegistry::builtin_cached()),
            session_dir,
            &mut proto,
        )
        .expect("apply must not error");

        assert!(
            !proto.work_queue_json.is_empty(),
            "work_queue_json must be copied into proto SessionEntry field 23"
        );
        let parsed: serde_json::Value = serde_json::from_str(&proto.work_queue_json).unwrap();
        assert_eq!(parsed["nodes"][0]["node_id"], "n1");
    }
}
