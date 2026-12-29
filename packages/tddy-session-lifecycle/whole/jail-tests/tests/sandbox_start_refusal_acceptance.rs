//! Acceptance: a sandboxed session on a host that cannot build a jail is refused, never started
//! unconfined.
//!
//! The daemon is pointed (`sandbox_cgroup.base_path`, the operator's own setting) at a cgroup base
//! beneath a regular file, which no host can create. So the cgroups backend has no jail to give
//! whether or not the host permits user namespaces, and the test needs neither. This binary holds no
//! other test: the backend prepares its cgroup base once per process.
//!
//! macOS has no setting that takes its Seatbelt backend away, so the suite is not built there.
#![cfg(not(target_os = "macos"))]

use tddy_rpc::{Code, Request};
use tddy_service::proto::session::SessionService as SessionServiceTrait;

mod sandboxed_claude_support;

use sandboxed_claude_support::{
    a_service_with_coding_agents, a_stub_bin_with_tddy_tools, create_test_repo_with_origin,
    register_project, sandbox_start_request, write_daemon_config, write_echo_argv_script,
};

#[tokio::test]
async fn a_sandboxed_start_on_a_host_without_a_jail_backend_is_refused_with_failed_precondition() {
    // Given a daemon whose host has no cgroup subtree to build a jail in
    let repo_dir = tempfile::tempdir().unwrap();
    create_test_repo_with_origin(repo_dir.path());
    let sessions_tmp = tempfile::tempdir().unwrap();
    register_project(&sessions_tmp.path().join("projects"), repo_dir.path());
    let not_a_directory = sessions_tmp.path().join("not-a-directory");
    std::fs::write(&not_a_directory, "").unwrap();
    let (_cfg_dir, config) = write_daemon_config(&format!(
        "sandbox_cgroup:\n  base_path: {}/cgroup\n",
        not_a_directory.display()
    ));
    let stub = write_echo_argv_script(repo_dir.path());
    let stub_bin = a_stub_bin_with_tddy_tools(sessions_tmp.path());
    let service =
        a_service_with_coding_agents(config, sessions_tmp.path().to_path_buf(), stub_bin, &stub);

    // When
    let err = service
        .start_session(Request::direct(sandbox_start_request()))
        .await
        .expect_err("a sandboxed StartSession must fail without a jail backend");

    // Then
    assert_eq!(
        err.code,
        Code::FailedPrecondition,
        "unsupported sandbox must map to failed_precondition"
    );
    assert!(
        err.message.contains("sandbox unsupported"),
        "error must explain sandbox is unavailable: {}",
        err.message
    );
}
