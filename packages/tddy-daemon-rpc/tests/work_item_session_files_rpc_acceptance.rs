//! Acceptance: a work item attach names a session's file — the queue owner's uploads, or the
//! uploads and artifacts of another session of the same project.
//!
//! Changeset: `docs/dev/1-WIP/2026-11-30-work-item-attach-session-files.md`
//!
//! Today an upload is unreachable: the artifact arm is rooted at `artifacts/`, so
//! `../uploads/<id>/<file>` is refused as a traversal, and no arm names another session.

mod support;

use pretty_assertions::assert_eq;
use support::{a_host, Host, InProcessPeers, HOST_A, OTHER_PROJECT, THIS_PROJECT};
use tddy_core::changeset::{WorkItem, WorkQueue};
use tddy_core::session_work_queue::SessionWorkQueues;
use tddy_rpc::{Code, Request};
use tddy_service::proto::types::HostDocumentScope;
use tddy_service::proto::work_queue::work_queue_file_source::Origin;
use tddy_service::proto::work_queue::{
    AttachWorkItemFileRequest, WorkQueueAddress, WorkQueueFileSource, WorkQueueService,
    WorkQueueSessionFileRef,
};
use tddy_session_lifecycle::test_util::TEST_TOKEN;
use tddy_testing_commons::builders::a_session_metadata;

const OWNER: &str = "queue-owner-session-files";
const CHILD: &str = "child-of-the-owner";
const STRANGER: &str = "session-of-another-project";
const ITEM: &str = "n1";

fn a_host_holding_a_queue_with_one_item() -> (Host, WorkQueueAddress) {
    let host = a_host(HOST_A, &std::sync::Arc::new(InProcessPeers::default()));
    let queues = SessionWorkQueues::new(host.sessions.path().join("sessions"));
    queues
        .create_for_session(OWNER, THIS_PROJECT, 0)
        .expect("the owner gets its queue");
    queues
        .update(OWNER, |queue| {
            *queue = WorkQueue {
                version: 1,
                nodes: vec![WorkItem {
                    node_id: ITEM.to_string(),
                    title: "Use the mock-up".to_string(),
                    ..WorkItem::default()
                }],
                ..WorkQueue::default()
            }
        })
        .expect("the queue is filled");
    a_session_in(&host, OWNER, THIS_PROJECT);
    let address = WorkQueueAddress {
        project_id: THIS_PROJECT.to_string(),
        queue_id: OWNER.to_string(),
        daemon_instance_id: HOST_A.to_string(),
    };
    (host, address)
}

fn session_dir(host: &Host, session_id: &str) -> std::path::PathBuf {
    host.sessions.path().join("sessions").join(session_id)
}

/// `session_id` is recorded as a session of `project_id` on the host.
fn a_session_in(host: &Host, session_id: &str, project_id: &str) {
    let dir = session_dir(host, session_id);
    std::fs::create_dir_all(&dir).expect("session dir");
    let meta = a_session_metadata()
        .with_session_id(session_id)
        .with_project_id(project_id)
        .build();
    tddy_core::session_metadata::write_session_metadata(&dir, &meta).expect("metadata");
}

/// A file a user uploaded to `session_id`, as `uploads/<upload_id>/<file_name>`.
fn an_upload(host: &Host, session_id: &str, upload_id: &str, file_name: &str, bytes: &[u8]) {
    let dir = session_dir(host, session_id)
        .join("uploads")
        .join(upload_id);
    std::fs::create_dir_all(&dir).expect("upload dir");
    std::fs::write(dir.join(file_name), bytes).expect("upload");
}

fn an_artifact(host: &Host, session_id: &str, file_name: &str, bytes: &[u8]) {
    let dir = session_dir(host, session_id).join("artifacts");
    std::fs::create_dir_all(&dir).expect("artifacts dir");
    std::fs::write(dir.join(file_name), bytes).expect("artifact");
}

fn session_file(session_id: &str, scope: HostDocumentScope, path: &str) -> WorkQueueFileSource {
    WorkQueueFileSource {
        origin: Some(Origin::SessionFile(WorkQueueSessionFileRef {
            session_id: session_id.to_string(),
            scope: scope as i32,
            relative_path: path.to_string(),
        })),
    }
}

async fn attach(
    host: &Host,
    address: &WorkQueueAddress,
    basename: &str,
    source: WorkQueueFileSource,
) -> Result<String, tddy_rpc::Status> {
    host.daemon
        .attach_work_item_file(Request::direct(AttachWorkItemFileRequest {
            session_token: TEST_TOKEN.to_string(),
            queue: Some(address.clone()),
            item_id: ITEM.to_string(),
            basename: basename.to_string(),
            source: Some(source),
        }))
        .await
        .map(|answer| answer.into_inner().work_queue_json)
}

fn item_files(work_queue_json: &str) -> serde_json::Value {
    let plan: serde_json::Value = serde_json::from_str(work_queue_json).expect("JSON");
    plan["nodes"][0]["files"].clone()
}

fn stored_bytes(host: &Host, basename: &str) -> Option<Vec<u8>> {
    std::fs::read(
        session_dir(host, OWNER)
            .join("work-queue-files")
            .join(ITEM)
            .join(basename),
    )
    .ok()
}

#[tokio::test]
async fn the_owners_own_upload_is_attached() {
    // TODO(#bazel-rust-2 git-stub-remotes): moves to the stub
    let _host_git = tddy_workspace_bins::git_stub::host_git_until("git-stub-remotes");
    // Given — a user uploaded a mock-up to the orchestrator's session
    let (host, address) = a_host_holding_a_queue_with_one_item();
    an_upload(&host, OWNER, "up-1", "mockup.png", b"PNG-bytes");

    // When — the owner names it with no session (its own)
    let answered = attach(
        &host,
        &address,
        "mockup.png",
        session_file("", HostDocumentScope::SessionUpload, "up-1/mockup.png"),
    )
    .await
    .expect("attached");

    // Then
    assert_eq!(
        item_files(&answered),
        serde_json::json!([{ "basename": "mockup.png", "size_bytes": 9 }])
    );
    assert_eq!(
        stored_bytes(&host, "mockup.png"),
        Some(b"PNG-bytes".to_vec())
    );
}

#[tokio::test]
async fn the_upload_stays_in_its_session_after_the_attach() {
    // TODO(#bazel-rust-2 git-stub-remotes): moves to the stub
    let _host_git = tddy_workspace_bins::git_stub::host_git_until("git-stub-remotes");
    // Given
    let (host, address) = a_host_holding_a_queue_with_one_item();
    an_upload(&host, OWNER, "up-1", "mockup.png", b"PNG-bytes");

    // When
    attach(
        &host,
        &address,
        "mockup.png",
        session_file("", HostDocumentScope::SessionUpload, "up-1/mockup.png"),
    )
    .await
    .expect("attached");

    // Then — copied, not consumed (unlike a staged upload)
    assert!(session_dir(&host, OWNER)
        .join("uploads/up-1/mockup.png")
        .is_file());
}

#[tokio::test]
async fn another_session_of_the_project_lends_its_upload_and_its_artifact() {
    // TODO(#bazel-rust-2 git-stub-remotes): moves to the stub
    let _host_git = tddy_workspace_bins::git_stub::host_git_until("git-stub-remotes");
    // Given
    let (host, address) = a_host_holding_a_queue_with_one_item();
    a_session_in(&host, CHILD, THIS_PROJECT);
    an_upload(&host, CHILD, "up-9", "log.txt", b"log");
    an_artifact(&host, CHILD, "findings.md", b"# Findings\n");

    // When
    attach(
        &host,
        &address,
        "log.txt",
        session_file(CHILD, HostDocumentScope::SessionUpload, "up-9/log.txt"),
    )
    .await
    .expect("the upload attaches");
    let answered = attach(
        &host,
        &address,
        "findings.md",
        session_file(CHILD, HostDocumentScope::SessionArtifact, "findings.md"),
    )
    .await
    .expect("the artifact attaches");

    // Then
    assert_eq!(
        item_files(&answered),
        serde_json::json!([
            { "basename": "log.txt", "size_bytes": 3 },
            { "basename": "findings.md", "size_bytes": 11 },
        ])
    );
}

#[tokio::test]
async fn a_session_of_another_project_is_refused() {
    // TODO(#bazel-rust-2 git-stub-remotes): moves to the stub
    let _host_git = tddy_workspace_bins::git_stub::host_git_until("git-stub-remotes");
    // Given
    let (host, address) = a_host_holding_a_queue_with_one_item();
    a_session_in(&host, STRANGER, OTHER_PROJECT);
    an_upload(&host, STRANGER, "up-1", "secret.txt", b"secret");

    // When
    let refusal = attach(
        &host,
        &address,
        "secret.txt",
        session_file(
            STRANGER,
            HostDocumentScope::SessionUpload,
            "up-1/secret.txt",
        ),
    )
    .await
    .expect_err("another project's session is not the queue's to read");

    // Then
    assert_eq!(refusal.code, Code::PermissionDenied);
    assert!(stored_bytes(&host, "secret.txt").is_none());
}

#[tokio::test]
async fn an_upload_path_that_is_not_upload_id_slash_file_is_refused() {
    // TODO(#bazel-rust-2 git-stub-remotes): moves to the stub
    let _host_git = tddy_workspace_bins::git_stub::host_git_until("git-stub-remotes");
    // Given
    let (host, address) = a_host_holding_a_queue_with_one_item();
    an_upload(&host, OWNER, "up-1", "mockup.png", b"PNG-bytes");

    // When
    let refusal = attach(
        &host,
        &address,
        "mockup.png",
        session_file(
            "",
            HostDocumentScope::SessionUpload,
            "../uploads/up-1/mockup.png",
        ),
    )
    .await
    .expect_err("a traversal stays refused");

    // Then
    assert_eq!(refusal.code, Code::InvalidArgument);
    assert!(stored_bytes(&host, "mockup.png").is_none());
}

#[tokio::test]
async fn a_scope_other_than_upload_or_artifact_is_refused() {
    // TODO(#bazel-rust-2 git-stub-remotes): moves to the stub
    let _host_git = tddy_workspace_bins::git_stub::host_git_until("git-stub-remotes");
    // Given
    let (host, address) = a_host_holding_a_queue_with_one_item();

    // When
    let refusal = attach(
        &host,
        &address,
        "x.md",
        session_file("", HostDocumentScope::SessionWorktree, "x.md"),
    )
    .await
    .expect_err("only uploads and artifacts are a session's files here");

    // Then
    assert_eq!(refusal.code, Code::InvalidArgument);
}
