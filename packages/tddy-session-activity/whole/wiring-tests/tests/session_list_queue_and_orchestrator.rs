//! The work queue and the orchestrator a session-list row names, listed with the shipped coding
//! agents.

mod support;

use std::fs;
use std::path::Path;

use pretty_assertions::assert_eq;
use support::NoContextDocs;
use tddy_service_interface::proto::session::SessionEntry as ProtoSessionEntry;
use tddy_session_activity::session_list_enrichment::{
    apply_session_list_status_to_proto, session_list_status_from_session_dir,
};
use tempfile::tempdir;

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
        session_dir.join(tddy_changeset_api::api::session_metadata::SESSION_METADATA_FILENAME),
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
        session_dir.join(tddy_changeset_api::api::session_metadata::SESSION_METADATA_FILENAME),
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
    use tddy_service_interface::proto::session::SessionEntry as ProtoSessionEntry;

    let dir = tempdir().unwrap();
    let session_dir = dir.path();

    fs::write(
        session_dir.join(tddy_changeset_api::api::session_metadata::SESSION_METADATA_FILENAME),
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
        &NoContextDocs,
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
        tddy_changeset_api::api::changeset::WorkQueue {
            version: 1,
            nodes: vec![tddy_changeset_api::api::changeset::WorkItem {
                node_id: "n1".to_string(),
                title: "Add token store".to_string(),
                ..Default::default()
            }],
            ..Default::default()
        },
    );

    fs::write(
        session_dir.join(tddy_changeset_api::api::session_metadata::SESSION_METADATA_FILENAME),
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
        session_dir.join(tddy_changeset_api::api::session_metadata::SESSION_METADATA_FILENAME),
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
    queue: tddy_changeset_api::api::changeset::WorkQueue,
) -> tddy_changeset_api::api::work_queue_store::WorkQueueRecord {
    let session_dir = dir.join("sessions").join(session_id);
    fs::create_dir_all(&session_dir).unwrap();
    let queues = tddy_changeset_api::api::session_work_queue::SessionWorkQueues::with_fs(
        dir.join("sessions"),
        std::sync::Arc::new(tddy_fs_testing::DiskFs),
    );
    queues
        .create_for_session(session_id, project_id, 0)
        .unwrap();
    queues.update(session_id, |q| *q = queue).unwrap();
    tddy_changeset_api::api::work_queue_store::WorkQueueStore::with_fs(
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
        session_dir.join(tddy_changeset_api::api::session_metadata::SESSION_METADATA_FILENAME),
        format!(
            "session_id: {session_id}\nproject_id: proj-stack-id\ncreated_at: '2026-11-14T10:00:00Z'\nupdated_at: '2026-11-14T10:05:00Z'\nstatus: active\nrepo_path: /tmp/repo\npid: 42\n"
        ),
    )
    .unwrap();
    tddy_changeset_api::api::store::write_changeset_on(
        &tddy_fs_testing::DiskFs,
        &session_dir,
        &tddy_changeset_api::api::changeset::Changeset::default(),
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
        tddy_changeset_api::api::changeset::WorkQueue::default(),
    );
    let session_dir = a_session_naming_a_stack(dir.path(), "orch-names-a-stack");
    let mut entry = ProtoSessionEntry {
        session_id: "orch-names-a-stack".to_string(),
        ..ProtoSessionEntry::default()
    };

    // When
    apply_session_list_status_to_proto(
        &NoContextDocs,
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
        &NoContextDocs,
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
    use tddy_service_interface::proto::session::SessionEntry as ProtoSessionEntry;

    let dir = tempdir().unwrap();
    let session_dir = dir.path().join("sessions").join("orch-proto-stack-sess");
    let session_dir = session_dir.as_path();
    fs::create_dir_all(session_dir).unwrap();
    let _queue = a_queue_owned_by(
        dir.path(),
        "proj-proto-stack",
        "orch-proto-stack-sess",
        tddy_changeset_api::api::changeset::WorkQueue {
            version: 1,
            nodes: vec![tddy_changeset_api::api::changeset::WorkItem {
                node_id: "n1".to_string(),
                title: "Root PR".to_string(),
                ..Default::default()
            }],
            ..Default::default()
        },
    );

    fs::write(
        session_dir.join(tddy_changeset_api::api::session_metadata::SESSION_METADATA_FILENAME),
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
        &NoContextDocs,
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
