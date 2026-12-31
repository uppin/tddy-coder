//! The session-list rows of workflow sessions, listed with the shipped coding agents: status,
//! recipe and branch come from the session's changeset.

mod support;

use std::fs;

use pretty_assertions::{assert_eq, assert_ne};
use support::NoContextDocs;
use tddy_service_interface::proto::session::SessionEntry as ProtoSessionEntry;
use tddy_session_activity::session_list_enrichment::{
    apply_session_list_status_to_proto, session_list_status_from_session_dir,
};
use tempfile::tempdir;

#[test]
fn list_sessions_enrichment_matches_changeset_fixture() {
    let dir = tempdir().unwrap();
    let session_dir = dir.path();
    fs::write(
        session_dir.join(tddy_changeset_api::api::session_metadata::SESSION_METADATA_FILENAME),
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
fn apply_session_list_status_to_proto_updates_extended_fields() {
    let dir = tempdir().unwrap();
    let session_dir = dir.path();
    fs::write(
        session_dir.join(tddy_changeset_api::api::session_metadata::SESSION_METADATA_FILENAME),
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
        &NoContextDocs,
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
        session_dir.join(tddy_changeset_api::api::session_metadata::SESSION_METADATA_FILENAME),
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
        &NoContextDocs,
        &tddy_fs_testing::disk_fs(),
        Some(tddy_coding_agent_specs::CodingAgentRegistry::builtin_cached()),
        session_dir,
        &mut proto,
    )
    .unwrap();

    // Then
    assert_eq!(proto.branch, "feature/auth/token-store");
}

/// `tool_session_enrichment_has_empty_activity_status` — tool/workflow sessions must always
/// have `activity_status = ""` (never populated from changeset data).
#[test]
fn tool_session_enrichment_has_empty_activity_status() {
    let dir = tempdir().unwrap();
    let session_dir = dir.path().join("sess-tool-act-1");
    fs::create_dir_all(&session_dir).unwrap();

    // Write a standard tool session + changeset
    use tddy_changeset_api::api::session_metadata::SessionMetadata;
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
    tddy_changeset_api::api::session_metadata::write_session_metadata_on(
        &tddy_fs_testing::DiskFs,
        &session_dir,
        &metadata,
    )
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
        session_dir.join(tddy_changeset_api::api::session_metadata::SESSION_METADATA_FILENAME),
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
        session_dir.join(tddy_changeset_api::api::session_metadata::SESSION_METADATA_FILENAME),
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
        session_dir.join(tddy_changeset_api::api::session_metadata::SESSION_METADATA_FILENAME),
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
    use tddy_service_interface::proto::session::SessionEntry as ProtoSessionEntry;

    let dir = tempdir().unwrap();
    let session_dir = dir.path();

    fs::write(
        session_dir.join(tddy_changeset_api::api::session_metadata::SESSION_METADATA_FILENAME),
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
        &NoContextDocs,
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
