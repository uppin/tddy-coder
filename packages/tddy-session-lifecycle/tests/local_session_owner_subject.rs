//! Integration: a local CLI session started through `StartSession` records its caller's
//! `owner_subject` in `.session.yaml`, and resuming a local session that recorded none backfills
//! `owner_subject` from its resume caller so `tddy-tools git-ssh` knows who to ask for a locked key.

#[allow(dead_code)]
mod ensure_project_home_world;
#[allow(dead_code)]
mod project_home_support;

use ensure_project_home_world::{a_claude_cli_spec, a_daemon_with_a_project};
use pretty_assertions::assert_eq;
use project_home_support::{a_caller_token, this_daemons_session_tokens, PROJECT_ID};
use tddy_rpc::Request;
use tddy_service::proto::session::{
    ResumeSessionRequest, SessionService as SessionServiceTrait, StartSessionRequest,
};

fn caller_login() -> String {
    this_daemons_session_tokens()
        .verifier()
        .verify_now(a_caller_token())
        .expect("the test caller token verifies")
        .login
}

#[tokio::test]
async fn a_local_cli_session_records_its_callers_owner_subject_in_session_metadata() {
    // TODO(#bazel-rust-2 git-stub-remotes): moves to the stub
    let _host_git = tddy_workspace_bins::git_stub::host_git_until("git-stub-remotes");
    // Given a daemon with a project
    let world = a_daemon_with_a_project();

    // When a caller starts an ordinary local claude-cli session (no target)
    let session_id = world
        .home
        .service
        .start_session(Request::direct(StartSessionRequest {
            session_token: a_caller_token().to_string(),
            project_id: PROJECT_ID.to_string(),
            ..a_claude_cli_spec()
        }))
        .await
        .expect("a local claude-cli session starts")
        .into_inner()
        .session_id;

    // Then the session's persisted metadata records the caller as its owner_subject
    let session_dir =
        tddy_core::session_lifecycle::unified_session_dir_path(world.home.data.path(), &session_id);
    let meta = tddy_core::read_session_metadata(&session_dir).expect("session metadata exists");
    assert_eq!(meta.owner_subject, Some(caller_login()));
}

#[tokio::test]
async fn a_resumed_local_cli_session_without_an_owner_backfills_owner_subject_from_its_caller() {
    // TODO(#bazel-rust-2 git-stub-remotes): moves to the stub
    let _host_git = tddy_workspace_bins::git_stub::host_git_until("git-stub-remotes");
    // Given an existing stopped local claude-cli session whose .session.yaml recorded no owner_subject
    let world = a_daemon_with_a_project();
    let session_id = world
        .home
        .service
        .start_session(Request::direct(StartSessionRequest {
            session_token: a_caller_token().to_string(),
            project_id: PROJECT_ID.to_string(),
            ..a_claude_cli_spec()
        }))
        .await
        .expect("a local claude-cli session starts")
        .into_inner()
        .session_id;
    world.stop(&session_id).await;
    let session_dir =
        tddy_core::session_lifecycle::unified_session_dir_path(world.home.data.path(), &session_id);
    let mut meta = tddy_core::read_session_metadata(&session_dir).expect("session metadata");
    meta.owner_subject = None;
    tddy_core::write_session_metadata(&session_dir, &meta).expect("clear owner_subject");

    // When the caller resumes the local session
    world
        .home
        .service
        .resume_session(Request::direct(ResumeSessionRequest {
            session_token: a_caller_token().to_string(),
            session_id: session_id.clone(),
            legacy_connect: false,
        }))
        .await
        .expect("the local session resumes");

    // Then the resumed metadata backfills owner_subject with the resume caller
    let updated = tddy_core::read_session_metadata(&session_dir).expect("updated session metadata");
    assert_eq!(updated.owner_subject, Some(caller_login()));
}
