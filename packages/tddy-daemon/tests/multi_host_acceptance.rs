//! Multi-host daemon selection — acceptance tests from the feature PRD Testing Plan.
//!
//! These assert routing, per-host project paths, and cross-daemon safety.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use serial_test::serial;
use tddy_core::testing::a_session_metadata;
use tddy_daemon::config::DaemonConfig;
use tddy_daemon_kernel::daemon_identity::local_instance_id_for_config;
use tddy_daemon_kernel::peer_forwarding::CommonRoom;
use tddy_daemon_livekit::livekit_peer_discovery::{AdvertisedSigningKey, CommonRoomPeerRegistry};
use tddy_host_service::peer_routing::PeerRouting;
use tddy_room_testkit::{HubEligibleDaemonSource, HubPeerForwarder, RoomHub};
use tddy_rpc::{Code, Request};
use tddy_service::proto::session::{
    DeleteSessionRequest, ListSessionsRequest, SessionService as SessionServiceTrait,
    StartSessionRequest,
};
use tddy_session_lifecycle::connection_service::DaemonSessionHost;
use tddy_session_lifecycle::test_util::{test_service, TEST_TOKEN};

/// The hub is fresh per test, so the room name needs no uniqueness.
const ACCEPTANCE_ROOM: &str = "acceptance-common-room";
const REMOTE_PEER_INSTANCE_ID: &str = "acceptance-daemon-b";
const REMOTE_ROUTING_PROJECT_ID: &str = "remote-routing-proj";

/// The identity a daemon serves `the pre-unbundle monolithic RPC coordinate` on — a fixed `daemon-` prefix over
/// its instance id, the way `main.rs` joins the common room. The bare instance id is the discovery
/// participant's, which publishes the advertisement and serves no RPC.
/// See `docs/ft/web/daemon-selector-livekit-rpc.md`.
fn rpc_identity(instance_id: &str) -> String {
    format!("daemon-{instance_id}")
}

/// Returns the path to the `true` binary — `/usr/bin/true` on macOS, `/bin/true` on Linux.
fn true_bin() -> &'static str {
    if cfg!(target_os = "macos") {
        "/usr/bin/true"
    } else {
        "/bin/true"
    }
}

/// A script standing in for a `tddy-coder` process that starts up successfully: ignores every
/// argument `spawn_as_user` appends (`--daemon --grpc ...`) and sleeps well past
/// `spawn_as_user`'s startup-grace-period check, so routing a `StartSession` to it is reported
/// as OK rather than "exited immediately after starting" — unlike `true_bin()`, which exits in
/// ~0ms and would trip that check. Returns the owning `TempDir` alongside the script path so the
/// caller can keep it alive for the duration of the spawned process.
fn a_fake_tddy_coder_that_outlives_the_startup_grace_period() -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("fake-tddy-coder.sh");
    tddy_testing_commons::stub_scripts::write_executable_script(&path, "#!/bin/sh\nsleep 2\n");
    (dir, path)
}

fn write_daemon_yaml(
    daemon_instance_id: Option<&str>,
    os_user: &str,
    tddy_coder: &Path,
) -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("daemon.yaml");
    let id_block = daemon_instance_id
        .map(|id| format!("daemon_instance_id: {id}\n"))
        .unwrap_or_default();
    let true_path = true_bin();
    let tddy_coder = tddy_coder.display();
    let yaml = format!(
        r#"
{id_block}allowed_tools:
  - path: {true_path}
    label: t
  - path: {tddy_coder}
    label: fake tddy-coder
livekit:
  enabled: true
  url: ws://127.0.0.1:7880
  api_key: devkey
  api_secret: secret
  common_room: {ACCEPTANCE_ROOM}
"#
    );
    std::fs::write(&path, yaml).unwrap();
    std::fs::write(
        dir.path().join("users.yaml"),
        format!("- github_user: \"testuser\"\n  os_user: \"{os_user}\"\n"),
    )
    .unwrap();
    (dir, path)
}

type SessionsBaseResolver = Arc<dyn Fn(&str) -> Option<PathBuf> + Send + Sync>;
type UserResolver = Arc<dyn Fn(&str) -> Option<String> + Send + Sync>;

fn write_exited_session(session_dir: &std::path::Path, session_id: &str, pid: u32) {
    let metadata = a_session_metadata()
        .with_session_id(session_id)
        .with_status("exited")
        .with_repo_path("/tmp")
        .with_pid(pid)
        .with_tool("tddy-coder")
        .with_livekit_room("room")
        .build();
    tddy_core::write_session_metadata_on(&tddy_fs::DiskFs, session_dir, &metadata).unwrap();
}

/// Registry read/write preserves distinct paths for the same project id on host A vs host B.
#[test]
#[serial]
fn per_host_project_path_roundtrip() {
    // Given — a project with distinct checkout paths on two hosts
    let temp = tempfile::tempdir().unwrap();
    let projects_dir = temp.path().join("projects");
    std::fs::create_dir_all(&projects_dir).unwrap();

    let mut host_repo_paths = HashMap::new();
    host_repo_paths.insert("host-a".to_string(), "/home/alice/repos/app".to_string());
    host_repo_paths.insert("host-b".to_string(), "/home/bob/work/app".to_string());

    let project = tddy_projects::project_storage::ProjectData {
        project_id: "proj-same-id".to_string(),
        name: "app".to_string(),
        git_url: "https://github.com/org/repo.git".to_string(),
        main_repo_path: "/legacy/or/default/path".to_string(),
        main_branch_ref: None,
        remote_name: None,
        host_repo_paths,
        accounts: Vec::new(),
        local_gh: false,
        home_session_id: None,
        orchestrator_defaults: None,
        lifecycle: Default::default(),
    };
    tddy_projects::project_storage::write_projects_on(
        &tddy_fs_testing::DiskFs,
        &projects_dir,
        &[project],
    )
    .unwrap();

    // When
    let path_a = tddy_projects::project_storage::main_repo_path_for_host(
        &tddy_fs_testing::DiskFs,
        &projects_dir,
        "proj-same-id",
        "host-a",
    )
    .unwrap();
    let path_b = tddy_projects::project_storage::main_repo_path_for_host(
        &tddy_fs_testing::DiskFs,
        &projects_dir,
        "proj-same-id",
        "host-b",
    )
    .unwrap();

    // Then
    assert_eq!(
        path_a.as_deref(),
        Some("/home/alice/repos/app"),
        "host A must resolve to host A checkout path"
    );
    assert_eq!(
        path_b.as_deref(),
        Some("/home/bob/work/app"),
        "host B must resolve to host B checkout path"
    );
}

/// StartSession (or equivalent) with a selected daemon instance must yield a `livekit_server_identity`
/// that incorporates that instance and the new session id (browser / terminal routing).
#[test]
#[serial]
fn start_session_targets_selected_daemon_identity() {
    // Given
    let session_id = "sess-new-7f3a";
    let selected = "host-west";
    let expected = format!("daemon-{selected}-{session_id}");

    // When
    let got = tddy_spawn::spawner::livekit_server_identity_for_session(Some(selected), session_id);

    // Then
    assert_eq!(
        got, expected,
        "livekit_server_identity must match the selected daemon naming scheme"
    );
}

/// StartSession with a fabricated `daemon_instance_id` must fail with a documented gRPC code and an
/// actionable message (never `UNIMPLEMENTED` for “not found” semantics, and never silent local fallback).
#[tokio::test]
#[serial]
async fn start_session_unknown_daemon_instance_id_returns_clear_error() {
    // Given
    let temp = tempfile::tempdir().unwrap();
    let sessions_base = temp.path().join("sessions");
    std::fs::create_dir_all(&sessions_base).unwrap();
    let service = test_service(
        tddy_fs_testing::disk_fs(),
        sessions_base,
        tddy_session_lifecycle_testing::a_host_assembly(),
    )
    .with_host_git(std::sync::Arc::new(tddy_git::GitCli));

    // When
    let request = Request::direct(StartSessionRequest {
        session_token: TEST_TOKEN.to_string(),
        tool_path: "/bin/true".to_string(),
        project_id: "not-consulted-before-daemon-routing".to_string(),
        agent: String::new(),
        daemon_instance_id: "fabricated-peer-not-in-discovery".to_string(),
        recipe: String::new(),
        session_type: String::new(),
        model: String::new(),
        branch_worktree_intent: String::new(),
        new_branch_name: String::new(),
        selected_integration_base_ref: String::new(),
        selected_branch_to_work_on: String::new(),
        initial_prompt: String::new(),
        permission_mode: String::new(),
        work_queue_parent: String::new(),
        sandbox: false,
        managed_codebase: false,
        specialized_agents: vec![],
        ..Default::default()
    });
    // Then
    let err = service
        .start_session(request)
        .await
        .expect_err("StartSession for unknown / non-connected peer must not succeed");
    assert!(
        matches!(
            err.code,
            Code::FailedPrecondition | Code::InvalidArgument | Code::NotFound
        ),
        "expected failed_precondition, invalid_argument, or not_found for unknown peer; got {:?}: {}",
        err.code,
        err.message
    );
    let msg = err.message.to_ascii_lowercase();
    assert!(
        msg.contains("unknown")
            || msg.contains("not connected")
            || msg.contains("eligible")
            || msg.contains("peer")
            || msg.contains("daemon")
            || msg.contains("discover"),
        "error message should explain unknown or stale peer; got: {}",
        err.message
    );
}

/// StartSession targeting a discovered peer’s `daemon_instance_id` must return gRPC OK and run on that peer
/// (a forwarded RPC to the peer daemon’s **ConnectionService**).
#[tokio::test]
#[serial]
async fn start_session_remote_daemon_instance_id_routes_to_peer() {
    // Given — two daemons in a common room (the in-memory hub); daemon B (peer) advertises itself
    let hub = RoomHub::new();

    let repo_tmp = tempfile::tempdir().unwrap();
    let repo_path = repo_tmp.path();
    let (_fake_tddy_coder_dir, fake_tddy_coder_path) =
        a_fake_tddy_coder_that_outlives_the_startup_grace_period();
    assert!(
        tddy_workspace_bins::git_stub::command()
            .args(["init", "-q"])
            .current_dir(repo_path)
            .status()
            .expect("git init")
            .success(),
        "git init for acceptance repo"
    );

    let os_user = std::env::var("USER").expect("USER required for spawn identity (passwd entry)");

    let project = tddy_projects::project_storage::ProjectData {
        project_id: REMOTE_ROUTING_PROJECT_ID.to_string(),
        name: "remote-routing".to_string(),
        git_url: "https://example.invalid/tddy-remote-routing.git".to_string(),
        main_repo_path: repo_path.display().to_string(),
        main_branch_ref: None,
        remote_name: None,
        host_repo_paths: HashMap::new(),
        accounts: Vec::new(),
        local_gh: false,
        home_session_id: None,
        orchestrator_defaults: None,
        lifecycle: Default::default(),
    };
    // Project will be written to sessions_b/projects/ after sessions_b is created below.

    // Both hosts allow the stand-in tddy-coder: a tool session's `tool_path` must be one of the
    // daemon's `allowed_tools`.
    let (_tmp_a, path_a) = write_daemon_yaml(None, &os_user, &fake_tddy_coder_path);
    let (_tmp_b, path_b) = write_daemon_yaml(
        Some(REMOTE_PEER_INSTANCE_ID),
        &os_user,
        &fake_tddy_coder_path,
    );
    let config_a = DaemonConfig::load_on(&tddy_fs::DiskFs, &path_a).unwrap();
    let config_b = DaemonConfig::load_on(&tddy_fs::DiskFs, &path_b).unwrap();

    let user_resolver: UserResolver = Arc::new(|token| {
        if token == TEST_TOKEN {
            Some("testuser".to_string())
        } else {
            None
        }
    });

    let sessions_b = tempfile::tempdir().unwrap();
    // Register project where connection_service looks: {tddy_data_dir}/projects/
    let projects_dir_b = sessions_b.path().join("projects");
    tddy_projects::project_storage::write_projects_on(
        &tddy_fs_testing::DiskFs,
        &projects_dir_b,
        &[project],
    )
    .unwrap();
    let base_b = sessions_b.path().to_path_buf();
    let resolver_b: SessionsBaseResolver = Arc::new(move |_| Some(base_b.clone()));
    let service_b = DaemonSessionHost::new(
        tddy_fs_testing::disk_fs(),
        config_b.clone(),
        resolver_b,
        sessions_b.path().to_path_buf(),
        user_resolver.clone(),
        None,
        tddy_spawn::supervisor_client::SpawnBackendChoice::ForkedWorker,
        tddy_session_lifecycle::peer_routing::PeerRouting::local_only(&config_b),
        Arc::new(tddy_daemon_kernel::operator_channel::NoOperatorChannel),
        Arc::new(
            tddy_session_lifecycle::claude_cli_session::CliSessionManager::new(
                tddy_fs_testing::disk_fs(),
            ),
        ),
        tddy_session_lifecycle::test_util::builtin_coding_agents(&tddy_fs_testing::disk_fs()),
        tddy_session_lifecycle_testing::a_host_assembly(),
    )
    .with_session_files(Arc::new(
        tddy_session_files::host_session_files::SessionFilesOnHost {
            manifests: Arc::new(tddy_session_lifecycle::test_util::NoKnownRecipes),
        },
    ))
    .with_host_git(std::sync::Arc::new(tddy_git::GitCli))
    .with_harness_profiles(std::sync::Arc::new(
        tddy_discovery_api::api::harness_profile::DirectoryHarnessProfiles,
    ));

    // Daemon B's discovery participant: bare instance id, publishes the advertisement A discovers.
    let _b_advertisement =
        hub.advertise_daemon(ACCEPTANCE_ROOM, &config_b, &AdvertisedSigningKey::default());

    // Daemon B's RPC participant: `daemon-{instance_id}`, the identity A's forward addresses.
    let service_b = Arc::new(service_b);
    let connection_server =
        tddy_service::SessionServiceServer::new(service_b.session_lifecycle_service());
    let _b_rpc = hub.join(ACCEPTANCE_ROOM, &rpc_identity(REMOTE_PEER_INSTANCE_ID), "");
    _b_rpc.serve(Arc::new(connection_server));

    let sessions_a = tempfile::tempdir().unwrap();
    let base_a = sessions_a.path().to_path_buf();
    let resolver_a: SessionsBaseResolver = Arc::new(move |_| Some(base_a.clone()));
    let registry = Arc::new(CommonRoomPeerRegistry::new());
    let _attach_a = hub.attach_registry(
        ACCEPTANCE_ROOM,
        &local_instance_id_for_config(&config_a),
        registry.clone(),
    );
    let common_room_a = CommonRoom::new(
        HubPeerForwarder::new(
            hub.clone(),
            ACCEPTANCE_ROOM,
            rpc_identity(&local_instance_id_for_config(&config_a)),
        ),
        &config_a,
    );
    let eligible: Arc<dyn tddy_host_service::multi_host::EligibleDaemonSource> =
        HubEligibleDaemonSource::new(Arc::new(config_a.clone()), registry, common_room_a.clone());
    // The readiness probe below asks *which peers are visible*, which is `host.HostService`'s
    // question since `#unbundle` node 1. Built over the same eligible source the connection service
    // routes on, so "the peer is discoverable" and "StartSession can reach it" are one fact.
    let hosts_a = tddy_host_service::HostServiceImpl::new(
        config_a.clone(),
        sessions_a.path(),
        Arc::clone(&user_resolver),
        tddy_fs_testing::disk_fs(),
    )
    .with_eligible_daemon_source(Arc::clone(&eligible));
    let service_a = DaemonSessionHost::new(
        tddy_fs_testing::disk_fs(),
        config_a.clone(),
        resolver_a,
        sessions_a.path().to_path_buf(),
        user_resolver,
        None,
        tddy_spawn::supervisor_client::SpawnBackendChoice::ForkedWorker,
        PeerRouting::new(config_a.clone(), eligible, Some(common_room_a)),
        Arc::new(tddy_daemon_kernel::operator_channel::NoOperatorChannel),
        Arc::new(
            tddy_session_lifecycle::claude_cli_session::CliSessionManager::new(
                tddy_fs_testing::disk_fs(),
            ),
        ),
        tddy_session_lifecycle::test_util::builtin_coding_agents(&tddy_fs_testing::disk_fs()),
        tddy_session_lifecycle_testing::a_host_assembly(),
    )
    .with_session_files(Arc::new(
        tddy_session_files::host_session_files::SessionFilesOnHost {
            manifests: Arc::new(tddy_session_lifecycle::test_util::NoKnownRecipes),
        },
    ))
    .with_host_git(std::sync::Arc::new(tddy_git::GitCli))
    .with_harness_profiles(std::sync::Arc::new(
        tddy_discovery_api::api::harness_profile::DirectoryHarnessProfiles,
    ));

    tokio::time::timeout(Duration::from_secs(45), async {
        loop {
            let daemons = tddy_service::proto::host::HostService::list_eligible_daemons(
                &hosts_a,
                Request::direct(tddy_service::proto::host::ListEligibleDaemonsRequest {
                    session_token: TEST_TOKEN.to_string(),
                }),
            )
            .await
            .expect("ListEligibleDaemons")
            .into_inner()
            .daemons;
            if daemons
                .iter()
                .any(|d| d.instance_id == REMOTE_PEER_INSTANCE_ID)
            {
                break;
            }
            tokio::time::sleep(Duration::from_millis(400)).await;
        }
    })
    .await
    .expect("timeout waiting for peer daemon in eligible list");

    // When — daemon A routes StartSession to the discovered peer
    let request = Request::direct(StartSessionRequest {
        session_token: TEST_TOKEN.to_string(),
        tool_path: fake_tddy_coder_path.to_str().unwrap().to_string(),
        project_id: REMOTE_ROUTING_PROJECT_ID.to_string(),
        agent: String::new(),
        daemon_instance_id: REMOTE_PEER_INSTANCE_ID.to_string(),
        recipe: String::new(),
        session_type: "tool".to_string(),
        model: String::new(),
        branch_worktree_intent: String::new(),
        new_branch_name: String::new(),
        selected_integration_base_ref: String::new(),
        selected_branch_to_work_on: String::new(),
        initial_prompt: String::new(),
        permission_mode: String::new(),
        work_queue_parent: String::new(),
        sandbox: false,
        managed_codebase: false,
        specialized_agents: vec![],
        ..Default::default()
    });
    let response = service_a.start_session(request).await.unwrap_or_else(|e| {
        panic!(
            "StartSession for eligible remote peer must return OK; got {:?}: {}",
            e.code, e.message
        )
    });
    // Then
    let inner = response.into_inner();
    assert!(!inner.session_id.is_empty());
    let expected_identity = tddy_spawn::spawner::livekit_server_identity_for_session(
        Some(REMOTE_PEER_INSTANCE_ID),
        &inner.session_id,
    );
    assert_eq!(inner.livekit_server_identity, expected_identity);
}

/// SessionEntry.daemon_instance_id must be populated for listed sessions.
#[tokio::test]
#[serial]
async fn session_entry_includes_daemon_instance_id() {
    // Given
    let temp = tempfile::tempdir().unwrap();
    let sessions_base = temp.path().to_path_buf();
    let session_id = "sess-host-check";
    let session_dir =
        tddy_core::session_lifecycle::unified_session_dir_path(&sessions_base, session_id);
    std::fs::create_dir_all(&session_dir).unwrap();
    write_exited_session(&session_dir, session_id, 99999);
    let service = test_service(
        tddy_fs_testing::disk_fs(),
        sessions_base,
        tddy_session_lifecycle_testing::a_host_assembly(),
    )
    .with_host_git(std::sync::Arc::new(tddy_git::GitCli));

    // When
    let response = service
        .list_sessions(Request::direct(ListSessionsRequest {
            session_token: TEST_TOKEN.to_string(),
            include_peers: false,
            include_starts: false,
        }))
        .await
        .expect("ListSessions must not return an error");

    // Then
    let sessions = &response.into_inner().sessions;
    assert!(!sessions.is_empty(), "must list the written session");
    let entry = sessions
        .iter()
        .find(|s| s.session_id == session_id)
        .expect("session must be in the list");
    assert!(
        !entry.daemon_instance_id.is_empty(),
        "daemon_instance_id must be populated on listed sessions, got empty string"
    );
}

/// Resume / connect / delete / signal against a daemon that does not own the session must fail with
/// a clear ownership / routing status (not success and not ambiguous empty data).
#[tokio::test]
#[serial]
async fn cross_daemon_session_operation_rejected() {
    // Given — session exists only on daemon A's sessions base
    let mut child = std::process::Command::new("true")
        .spawn()
        .expect("spawn true");
    let pid = child.id();
    let _ = child.wait();

    let temp = tempfile::tempdir().unwrap();
    let sessions_base_a = temp.path().join("sessions_daemon_a");
    let sessions_base_b = temp.path().join("sessions_daemon_b");
    let session_id = "session-owned-by-a-only";
    let session_dir_a = sessions_base_a.join(session_id);
    std::fs::create_dir_all(&session_dir_a).unwrap();
    write_exited_session(&session_dir_a, session_id, pid);
    let service_b = test_service(
        tddy_fs_testing::disk_fs(),
        sessions_base_b,
        tddy_session_lifecycle_testing::a_host_assembly(),
    );

    // When — daemon B attempts to delete daemon A's session
    let err = service_b
        .delete_session(Request::direct(DeleteSessionRequest {
            session_token: TEST_TOKEN.to_string(),
            session_id: session_id.to_string(),
        }))
        .await
        .expect_err("delete on non-owning daemon must not succeed");

    // Then
    assert_eq!(
        err.code,
        tddy_rpc::Code::FailedPrecondition,
        "cross-daemon session control must use failed_precondition (or documented equivalent), not ok"
    );
    let msg = err.message.to_ascii_lowercase();
    assert!(
        msg.contains("own")
            || msg.contains("daemon")
            || msg.contains("host")
            || msg.contains("routing"),
        "error should explain wrong daemon / ownership; got: {}",
        err.message
    );
}
