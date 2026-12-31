//! The session-list rows of sessions whose type a shipped coding agent declares: they run no
//! workflow, so they are read from the session's metadata.

mod support;

use std::fs;

use pretty_assertions::assert_eq;
use support::NoContextDocs;
use tddy_service_interface::proto::session::SessionEntry as ProtoSessionEntry;
use tddy_session_activity::session_list_enrichment::{
    apply_session_list_status_to_proto, session_list_status_from_session_dir,
};
use tempfile::tempdir;

#[test]
fn claude_cli_session_lists_the_branch_its_changeset_records() {
    // Given — a claude-cli session started from a project home with a new branch: the start
    // writes the branch it actually created (de-duplicated, so not the requested name) to the
    // changeset. Shape copied from a real session the bug was reported on.
    let dir = tempdir().unwrap();
    let session_dir = dir.path();
    fs::write(
        session_dir.join(tddy_changeset_api::api::session_metadata::SESSION_METADATA_FILENAME),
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
        &NoContextDocs,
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
        session_dir.join(tddy_changeset_api::api::session_metadata::SESSION_METADATA_FILENAME),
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
        &NoContextDocs,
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
    use tddy_changeset_api::api::session_metadata::SessionMetadata;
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
    tddy_changeset_api::api::session_metadata::write_session_metadata_on(
        &tddy_fs_testing::DiskFs,
        &session_dir,
        &metadata,
    )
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
    use tddy_changeset_api::api::session_metadata::SessionMetadata;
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
    tddy_changeset_api::api::session_metadata::write_session_metadata_on(
        &tddy_fs_testing::DiskFs,
        &session_dir,
        &metadata,
    )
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
    use tddy_changeset_api::api::session_metadata::SessionMetadata;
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
    tddy_changeset_api::api::session_metadata::write_session_metadata_on(
        &tddy_fs_testing::DiskFs,
        &session_dir,
        &metadata,
    )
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

/// `apply_session_list_status_to_proto_sets_activity_status` — when a claude-cli session has
/// `activity_status` in `.session.yaml`, `apply_session_list_status_to_proto` must copy it
/// to `proto.activity_status`. Tool/changeset sessions must produce an empty string.
/// `entry.activity_status`.
#[test]
fn apply_session_list_status_to_proto_sets_activity_status() {
    use tddy_changeset_api::api::session_metadata::SessionMetadata;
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
    tddy_changeset_api::api::session_metadata::write_session_metadata_on(
        &tddy_fs_testing::DiskFs,
        &session_dir,
        &metadata,
    )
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
        &NoContextDocs,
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
