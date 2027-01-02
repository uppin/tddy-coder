//! A daemon given no git operations refuses, by name, the RPC that reads a project's repository,
//! rather than answering it without what git would have said.

use tddy_daemon_rpc::test_util::test_service;
use tddy_rpc::{Code, Request};
use tddy_service_interface::proto::project::{ListProjectsRequest, ProjectService as _};
use tddy_session_lifecycle::test_util::TEST_TOKEN;

#[tokio::test]
async fn listing_projects_is_refused_by_name() {
    // Given a daemon with no git operations and no project yet
    let home = tempfile::tempdir().expect("home");
    let service = test_service(
        tddy_fs_testing::disk_fs(),
        home.path().to_path_buf(),
        tddy_session_lifecycle_testing::a_host_assembly(),
    );

    // When its projects are listed
    let refusal = service
        .list_projects(Request::direct(ListProjectsRequest {
            session_token: TEST_TOKEN.to_string(),
            local_only: true,
            include_deleted: false,
        }))
        .await
        .expect_err("the listing needs git");

    // Then it is refused by name
    assert_eq!(refusal.code, Code::FailedPrecondition);
    assert!(
        refusal
            .message
            .contains("this session host was given no git operations"),
        "{}",
        refusal.message
    );
}
