//! The daemon's session-addressed BSP service: a valid session lists that session's build
//! targets through the real build engine; an invalid token is rejected before anything runs.

use std::path::PathBuf;
use std::sync::Arc;

use tddy_bsp::bsp_service::{DaemonBspDeps, DaemonBspService, SessionPathsResolver};
use tddy_build::TddyBuildEngine;
use tddy_rpc::{Request, Status};
use tddy_service_interface::proto::bsp::{BspService as _, WorkspaceBuildTargetsRequest};

const A_RUST_LIBRARY: &str = "\
schema_version: 1
targets:
  - id: \"packages/foo:lib\"
    name: Foo library
    config: { type: rust_library, package: foo }
";

fn a_build_engine() -> Arc<dyn tddy_build::BuildEngine> {
    Arc::new(TddyBuildEngine::plain(
        tddy_fs_testing::disk_fs(),
        std::sync::Arc::new(tddy_task::TaskRegistryFactory),
        std::sync::Arc::new(tddy_actions::ProcessRuntime),
        std::sync::Arc::new(tddy_actions::tool::ProcessToolHost::new(
            tddy_fs_testing::disk_fs(),
        )),
    ))
}

/// A resolver that maps only the token `"good"` to the given paths.
fn a_resolver_for(session_dir: PathBuf, repo_root: PathBuf) -> SessionPathsResolver {
    Arc::new(move |token: &str, _session_id: &str| {
        if token == "good" {
            Ok((session_dir.clone(), repo_root.clone()))
        } else {
            Err(Status::unauthenticated("invalid or expired session"))
        }
    })
}

fn a_service(session_dir: PathBuf, repo_root: PathBuf) -> DaemonBspService {
    DaemonBspService::new(DaemonBspDeps {
        fs: tddy_fs_testing::disk_fs(),
        engine: a_build_engine(),
        registry: std::sync::Arc::new(tddy_build_plugins::plugin_registry()),
        resolver: a_resolver_for(session_dir, repo_root),
        tddy_data_dir: PathBuf::from("/unused"),
        tasks: Arc::new(tddy_task_contract::MemTasks::new()),
        catalogs: Arc::new(tddy_session_catalog::SqliteSessionCatalogs),
        actions: Arc::new(
            tddy_session_actions::session_actions::FsActionSummaryLister::new(
                tddy_fs_testing::disk_fs(),
            ),
        ),
    })
}

#[tokio::test]
async fn a_valid_session_lists_that_sessions_build_targets() {
    // Given — a repo with one target, reachable via the resolver for token "good".
    tddy_session_catalog::register_build_catalog_provider(tddy_bsp::build_catalog_provider(
        a_build_engine(),
        Arc::new(tddy_build_plugins::plugin_registry()),
    ));
    let repo = tempfile::tempdir().expect("repo tempdir");
    std::fs::create_dir_all(repo.path().join("packages/foo")).expect("mkdir");
    std::fs::write(repo.path().join("packages/foo/BUILD.yaml"), A_RUST_LIBRARY)
        .expect("write BUILD.yaml");
    let session = tempfile::tempdir().expect("session tempdir");
    let svc = a_service(session.path().to_path_buf(), repo.path().to_path_buf());

    // When
    let resp = svc
        .workspace_build_targets(Request::direct(WorkspaceBuildTargetsRequest {
            session_token: "good".to_string(),
            session_id: "s1".to_string(),
        }))
        .await
        .expect("ok");

    // Then
    let ids: Vec<String> = resp
        .into_inner()
        .targets
        .into_iter()
        .map(|t| t.id)
        .collect();
    assert_eq!(ids, vec!["packages/foo:lib".to_string()]);
}

#[tokio::test]
async fn an_invalid_session_token_is_rejected_as_unauthenticated() {
    // Given
    let svc = a_service(PathBuf::from("/unused"), PathBuf::from("/unused"));

    // When
    let err = svc
        .workspace_build_targets(Request::direct(WorkspaceBuildTargetsRequest {
            session_token: "bad".to_string(),
            session_id: "s1".to_string(),
        }))
        .await
        .expect_err("must reject");

    // Then
    assert_eq!(err.code(), tddy_rpc::Code::Unauthenticated);
}
