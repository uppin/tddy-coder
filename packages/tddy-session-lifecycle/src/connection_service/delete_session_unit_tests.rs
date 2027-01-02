// Test-only: included via `mod` under `#[cfg(test)]`, so the filesystem-port guard reads
// the whole file as test code and the real-disk fixtures below are the tests' fixtures, not
// production I/O.
#![cfg(test)]

use super::*;
use tddy_daemon_kernel::{SessionUserResolver, SessionsBaseResolver};
use tddy_service_interface::proto::session::DeleteSessionRequest;

fn make_unit_config() -> crate::config::DaemonConfig {
    let yaml = "";
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.yaml");
    std::fs::write(&path, yaml).unwrap();
    std::fs::write(
        std::path::Path::new(&(path))
            .parent()
            .expect("a config directory")
            .join("users.yaml"),
        "- github_user: \"u\"\n  os_user: \"u\"\n",
    )
    .unwrap();
    crate::config::DaemonConfig::load_on(&tddy_fs_testing::DiskFs, &path).unwrap()
}

fn make_unit_service(sessions_base: std::path::PathBuf) -> DaemonSessionHost {
    let config = make_unit_config();
    let base = sessions_base.clone();
    let sessions_base_resolver: SessionsBaseResolver = Arc::new(move |_| Some(base.clone()));
    let user_resolver: SessionUserResolver = Arc::new(|token| {
        if token == "valid" {
            Some("u".to_string())
        } else {
            None
        }
    });
    DaemonSessionHost::new(
        tddy_fs_testing::disk_fs(),
        config.clone(),
        sessions_base_resolver,
        sessions_base.clone(),
        user_resolver,
        None,
        tddy_spawn::supervisor_client::SpawnBackendChoice::ForkedWorker,
        crate::peer_routing::PeerRouting::local_only(&config),
        Arc::new(tddy_daemon_kernel::operator_channel::NoOperatorChannel),
        Arc::new(CliSessionManager::new(tddy_fs_testing::disk_fs())),
        crate::test_util::builtin_coding_agents(&tddy_fs_testing::disk_fs()),
        tddy_session_lifecycle_testing::a_host_assembly(),
    )
    .with_harness_profiles(std::sync::Arc::new(
        tddy_discovery_api::api::harness_profile::DirectoryHarnessProfiles,
    ))
}

/// Unit: delete_session rejects an invalid session token before touching the filesystem.
#[tokio::test]
async fn delete_session_unit_rejects_invalid_token() {
    let temp = tempfile::tempdir().unwrap();
    let service = make_unit_service(temp.path().to_path_buf());
    let request = Request::direct(DeleteSessionRequest {
        session_token: "bad-token".to_string(),
        session_id: "any-session".to_string(),
    });
    let result = service.delete_session(request).await;
    assert!(result.is_err(), "invalid token should return error");
    assert_eq!(result.unwrap_err().code, tddy_rpc::Code::Unauthenticated);
}

/// Daemon-direct contract (changeset 2026-07-12-fast-session-change): the web routes
/// `DeleteSession` directly to the daemon participant (`daemon-{instanceId}`) with the
/// caller's `session_token` — the coder is not on the path, so lifecycle control still works
/// when the coder participant is stuck. A caller with a valid token passes auth and reaches
/// session processing; with no such session on disk the result is a downstream error
/// (FailedPrecondition from `delete_session_directory`), NOT `Unauthenticated`. Behaviour is
/// unchanged from today (delete was always daemon-served); this test locks the contract.
#[tokio::test]
async fn delete_session_unit_accepts_daemon_direct_caller_with_valid_token() {
    let temp = tempfile::tempdir().unwrap();
    let service = make_unit_service(temp.path().to_path_buf());
    let request = Request::direct(DeleteSessionRequest {
        session_token: "valid".to_string(),
        session_id: "no-such-session".to_string(),
    });
    let result = service.delete_session(request).await;
    assert!(result.is_err(), "missing session should return an error");
    let code = result.unwrap_err().code;
    assert_ne!(
        code,
        tddy_rpc::Code::Unauthenticated,
        "relay caller with a valid token must pass the auth boundary (got {code:?}); \
             the daemon must treat the coder relay's forwarded session_token identically to a \
             direct web call"
    );
}
