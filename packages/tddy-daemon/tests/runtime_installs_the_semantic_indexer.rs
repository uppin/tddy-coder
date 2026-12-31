//! The daemon gives its session host the local semantic indexer (`#flat-t4` 52): a start on a
//! `runtime::build` daemon that asks for an index is refused by the indexer this build has, naming
//! the missing model.
//!
//! A host that was given no indexer refuses such a start with the same code and leading text, so
//! only the cause shows which of the two the daemon built.

// With the model compiled in the start would index, and download the model to do it.
#![cfg(not(feature = "local-model"))]

use prost::Message;
use tddy_daemon::config::DaemonConfig;
use tddy_daemon::runtime::{self, RuntimeOptions};
use tddy_projects::project_storage::{write_projects_on, ProjectData};
use tddy_rpc::{
    Code, MultiRpcService, RequestMetadata, RequestTransport, RpcBridge, RpcMessage, Status,
};
use tddy_service::proto::auth::{
    ExchangeCodeRequest, ExchangeCodeResponse, GetAuthUrlRequest, GetAuthUrlResponse,
};
use tddy_service::proto::session::{StartSessionRequest, StartSessionResponse};
use tempfile::TempDir;
use tokio::net::TcpListener;

const THE_STUB_USER: &str = "testuser";
const THE_STUB_USERS_CODE: &str = "testuser-code";
const THIS_PROJECT: &str = "019d105b-ac0f-78d3-9a89-409731145a3b";

#[tokio::test]
async fn a_start_asking_for_an_index_is_refused_by_the_daemons_own_indexer() {
    // Given a served daemon with a project a session can be started in
    let dir = tempfile::tempdir().expect("a temporary directory");
    let repo = a_repo_with_origin();
    a_registered_project(&dir, &repo);
    let runtime = runtime::build(
        a_stub_config_in(&dir).await,
        RuntimeOptions::for_binary(tddy_spawn::supervisor_client::SpawnBackendChoice::ForkedWorker),
    )
    .await
    .expect("the daemon runtime builds");
    let rpc = RpcBridge::new(MultiRpcService::new(runtime.entries));
    let token = a_login(&rpc).await;

    // When a session asking for a semantic index is started
    let refused = call::<_, StartSessionResponse>(
        &rpc,
        "session.SessionService",
        "StartSession",
        StartSessionRequest {
            session_token: token,
            project_id: THIS_PROJECT.to_string(),
            session_type: "workspace".to_string(),
            semantic_index: true,
            ..Default::default()
        },
    )
    .await
    .expect_err("this build has no embedding model, so the index cannot be built");

    // Then the refusal is the local indexer's, not that of a host with none
    assert_eq!(refused.code(), Code::FailedPrecondition);
    assert!(
        refused
            .message()
            .contains("requires the 'local-model' build feature"),
        "the daemon's indexer refuses the start, was {:?}",
        refused.message()
    );
}

fn a_registered_project(dir: &TempDir, repo: &TempDir) {
    write_projects_on(
        &tddy_fs_testing::DiskFs,
        &dir.path().join("tddy").join("projects"),
        &[ProjectData {
            project_id: THIS_PROJECT.to_string(),
            name: THIS_PROJECT.to_string(),
            git_url: String::new(),
            main_repo_path: repo.path().display().to_string(),
            main_branch_ref: Some("origin/main".to_string()),
            remote_name: None,
            host_repo_paths: Default::default(),
            accounts: Vec::new(),
            local_gh: false,
            home_session_id: None,
            orchestrator_defaults: None,
            lifecycle: Default::default(),
        }],
    )
    .expect("the project is registered");
}

/// A git repository with an `origin` it has pushed `main` to, so a worktree can be cut from it.
fn a_repo_with_origin() -> TempDir {
    let repo = tempfile::tempdir().expect("a temporary repository");
    let git = |args: &[&str]| {
        let status = tddy_workspace_bins::git_stub::command()
            .args(args)
            .current_dir(repo.path())
            .env("GIT_AUTHOR_NAME", "Test")
            .env("GIT_AUTHOR_EMAIL", "t@t.com")
            .env("GIT_COMMITTER_NAME", "Test")
            .env("GIT_COMMITTER_EMAIL", "t@t.com")
            .status()
            .expect("git runs");
        assert!(status.success(), "git {args:?} succeeds");
    };
    git(&["init", "-q", "-b", "main"]);
    git(&["config", "user.name", "Test"]);
    git(&["config", "user.email", "t@t.com"]);
    git(&["commit", "-q", "--allow-empty", "-m", "init"]);
    git(&["remote", "add", "origin", repo.path().to_str().unwrap()]);
    git(&["push", "-q", "-u", "origin", "main"]);
    repo
}

/// Sign in through the stub's redirect flow; returns the session token.
async fn a_login(rpc: &RpcBridge<MultiRpcService>) -> String {
    let url: GetAuthUrlResponse = call(rpc, "auth.AuthService", "GetAuthUrl", GetAuthUrlRequest {})
        .await
        .expect("an authorize url is handed out");
    let exchanged: ExchangeCodeResponse = call(
        rpc,
        "auth.AuthService",
        "ExchangeCode",
        ExchangeCodeRequest {
            code: THE_STUB_USERS_CODE.to_string(),
            state: url.state,
        },
    )
    .await
    .expect("the stub completes the login");
    exchanged.session_token
}

async fn call<Req: Message, Res: Message + Default>(
    rpc: &RpcBridge<MultiRpcService>,
    service: &str,
    method: &str,
    request: Req,
) -> Result<Res, Status> {
    let message = RpcMessage::new(
        request.encode_to_vec(),
        RequestMetadata::over(RequestTransport::InProcess),
    );
    let wire_bytes = match rpc.handle_messages(service, method, &[message]).await? {
        tddy_rpc::ResponseBody::Complete(mut chunks) => chunks.remove(0),
        _ => panic!("{service}/{method} is unary"),
    };
    Ok(Res::decode(&wire_bytes[..]).expect("a unary response decodes"))
}

/// Stub GitHub knowing [`THE_STUB_USER`] by [`THE_STUB_USERS_CODE`], a `users:` row for them,
/// and the data directory under `dir`.
async fn a_stub_config_in(dir: &TempDir) -> DaemonConfig {
    let yaml = format!(
        "listen:\n  web_port: {port}\n  web_host: 127.0.0.1\n\
         tddy_data_dir: \"{data_dir}\"\n\
         auth_storage: \"{auth_storage}\"\n\
         github:\n  stub: true\n  stub_codes: \"{THE_STUB_USERS_CODE}:{THE_STUB_USER}\"\n\
         users:\n  - github_user: {THE_STUB_USER}\n    os_user: {os_user}\n",
        port = a_free_tcp_port().await,
        data_dir = dir.path().join("tddy").display(),
        auth_storage = dir.path().join("auth").display(),
        os_user = the_os_user_this_process_runs_as(),
    );
    serde_yaml::from_str(&yaml).expect("the config fixture parses")
}

fn the_os_user_this_process_runs_as() -> String {
    // SAFETY: `getuid` has no preconditions and cannot fail.
    tddy_session_lifecycle::user_sessions_path::username_for_uid(unsafe { libc::getuid() })
        .expect("the test process runs as a named user")
}

/// A port that is free at this moment, so nothing in the fixture competes for a fixed one.
async fn a_free_tcp_port() -> u16 {
    TcpListener::bind(("127.0.0.1", 0))
        .await
        .expect("no loopback port was available")
        .local_addr()
        .expect("the bound listener has no address")
        .port()
}
