//! Acceptance: a session host that was given no workflow-recipe ports refuses what needs them.
//! Listing sessions, through `ListSessions` and through the `WatchSessions` feed, fails without a
//! manifest source rather than dropping the context documents; a demo VM start fails without a
//! demo-plan reader.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use futures_util::StreamExt;
use pretty_assertions::assert_eq;
use tddy_rpc::{Code, Request, Status};
use tddy_service::proto::demo_vm::StartDemoVmRequest;
use tddy_service::proto::session::{ListSessionsRequest, SessionService, WatchSessionsRequest};
use tddy_session_lifecycle::claude_cli_session::CliSessionManager;
use tddy_session_lifecycle::connection_service::DaemonSessionHost;
use tddy_session_lifecycle::test_util::{
    builtin_coding_agents, test_config, TEST_TOKEN, TEST_USER,
};

const THE_FEED_GIVES_UP_WITHIN: Duration = Duration::from_secs(45);

/// A host as `DaemonSessionHost::new` leaves it: no recipe port installed.
fn a_host_without_recipe_ports(sessions_base: PathBuf) -> DaemonSessionHost {
    let config = test_config(tddy_fs_testing::disk_fs());
    let base = sessions_base.clone();
    DaemonSessionHost::new(
        tddy_fs_testing::disk_fs(),
        config.clone(),
        Arc::new(move |_| Some(base.clone())),
        sessions_base,
        Arc::new(|token| (token == TEST_TOKEN).then(|| TEST_USER.to_string())),
        None,
        tddy_spawn::supervisor_client::SpawnBackendChoice::ForkedWorker,
        tddy_session_lifecycle::peer_routing::PeerRouting::local_only(&config),
        Arc::new(tddy_daemon_kernel::operator_channel::NoOperatorChannel),
        Arc::new(CliSessionManager::new(tddy_fs_testing::disk_fs())),
        builtin_coding_agents(&tddy_fs_testing::disk_fs()),
        tddy_sandbox_testing::a_sandbox_ports(),
    )
    .with_host_git(tddy_git_testing::repo_git())
}

fn a_sessions_base() -> tempfile::TempDir {
    let base = tempfile::tempdir().expect("a sessions base");
    std::fs::create_dir_all(base.path().join(tddy_core::output::SESSIONS_SUBDIR))
        .expect("the sessions directory");
    base
}

/// Writes under the sessions directory until dropped, so the feed lists again without waiting for
/// its fallback interval.
fn keep_changing(sessions_base: &Path) -> tokio::task::JoinHandle<()> {
    let sessions = sessions_base.join(tddy_core::output::SESSIONS_SUBDIR);
    tokio::spawn(async move {
        for change in 0.. {
            std::fs::create_dir_all(sessions.join(format!("change-{change}")))
                .expect("a change under the sessions directory");
            tokio::time::sleep(Duration::from_millis(500)).await;
        }
    })
}

#[track_caller]
fn assert_names_the_missing_manifests(status: &Status) {
    assert!(
        status
            .message
            .contains("no session artifact manifests are installed on this host"),
        "unexpected refusal: {}",
        status.message
    );
}

#[tokio::test]
async fn listing_sessions_without_a_manifest_source_is_a_failed_precondition() {
    // Given
    let base = a_sessions_base();
    let host = a_host_without_recipe_ports(base.path().to_path_buf());

    // When
    let listed = host
        .list_sessions(Request::direct(ListSessionsRequest {
            session_token: TEST_TOKEN.to_string(),
            ..Default::default()
        }))
        .await;

    // Then
    let status = listed.expect_err("the listing must be refused");
    assert_eq!(status.code, Code::FailedPrecondition);
    assert_names_the_missing_manifests(&status);
}

#[tokio::test]
async fn a_session_watch_without_a_manifest_source_ends_with_the_refusal() {
    // Given
    let base = a_sessions_base();
    let host = a_host_without_recipe_ports(base.path().to_path_buf());

    // When — the feed's own lister fails, and fails again on the next change
    let mut watched = host
        .watch_sessions(Request::direct(WatchSessionsRequest {
            session_token: TEST_TOKEN.to_string(),
            ..Default::default()
        }))
        .await
        .expect("the watch opens")
        .into_inner();
    let changes = keep_changing(base.path());
    let first = tokio::time::timeout(THE_FEED_GIVES_UP_WITHIN, watched.next())
        .await
        .expect("the feed must give up")
        .expect("the stream says why before it ends");
    changes.abort();

    // Then
    let status = first.expect_err("no list may be pushed");
    assert_names_the_missing_manifests(&status);
}

#[tokio::test]
async fn starting_a_demo_vm_without_a_demo_plan_reader_is_a_failed_precondition() {
    // Given
    let base = a_sessions_base();
    let host = a_host_without_recipe_ports(base.path().to_path_buf());

    // When
    let started = host
        .demo_vm_service_state()
        .start_demo_vm_at_coordinate(Request::direct(StartDemoVmRequest {
            session_token: TEST_TOKEN.to_string(),
            session_id: "a-session".to_string(),
        }))
        .await;

    // Then
    let status = started.expect_err("the start must be refused");
    assert_eq!(status.code, Code::FailedPrecondition);
    assert_eq!(
        status.message,
        "no demo plan reader is installed on this host"
    );
}
