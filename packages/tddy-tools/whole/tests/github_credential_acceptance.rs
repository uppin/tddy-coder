//! The PR tools' GitHub credential against a real session host: the token is asked for over
//! `TDDY_SOCKET` through the toolcall client this program installs, and a refusal reaches the agent
//! in the host's own words.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use async_trait::async_trait;
use serial_test::serial;
use tddy_core::session_actions::FsSessionActionEngine;
use tddy_core::toolcall::{GithubCredentialHandler, SocketToolcallClient, ToolcallRpcService};
use tddy_tools::github_credential::github_token_for_session;
use tddy_tools::host_ports::{install_host_ports, HostPorts};
use tddy_tools::server::PermissionServer;

/// The real ports, installed once for the process.
fn install_the_ports() {
    let disk = tddy_fs_testing::disk_fs();
    let _ = install_host_ports(HostPorts {
        toolcall: Arc::new(SocketToolcallClient::new(Arc::clone(&disk))),
        session_actions: Arc::new(FsSessionActionEngine::new(disk)),
    });
}

/// A session host that answers every `github-token` with a fixed outcome.
struct FixedCredential(Result<String, String>);

#[async_trait]
impl GithubCredentialHandler for FixedCredential {
    async fn github_token(&self) -> Result<String, String> {
        self.0.clone()
    }
}

/// Serve `outcome` on `socket` from a thread of its own, so a blocking caller on the test's thread
/// cannot starve it.
fn serve_github_token(socket: &Path, outcome: Result<String, String>) {
    let _ = tddy_core::toolcall::install_stdio_framing(tddy_stdio_testing::framing());
    install_the_ports();
    let bound = socket.to_path_buf();
    let (ready_tx, ready_rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let runtime = tokio::runtime::Runtime::new().expect("a runtime");
        runtime.block_on(async move {
            let listener = tokio::net::UnixListener::bind(&bound).expect("bind");
            ready_tx.send(()).ok();
            let handler: Arc<dyn GithubCredentialHandler> = Arc::new(FixedCredential(outcome));
            let (tx, _rx) = std::sync::mpsc::sync_channel(1);
            loop {
                let Ok((stream, _)) = listener.accept().await else {
                    break;
                };
                let service = ToolcallRpcService::new(
                    tx.clone(),
                    Arc::new(None),
                    Arc::new(None),
                    Arc::new(std::env::temp_dir()),
                )
                .with_github_credential_handler(Some(Arc::clone(&handler)));
                let (reader, writer) = stream.into_split();
                let connection = tddy_stdio_testing::framing().open(
                    Box::new(reader),
                    Box::new(writer),
                    Arc::new(service),
                    tddy_rpc::RequestTransport::UnixSocket,
                );
                tokio::spawn(connection.run);
            }
        });
    });
    ready_rx.recv().expect("the host is listening");
}

fn a_session_host_answering(outcome: Result<String, String>) -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().expect("a temporary directory");
    let socket = dir.path().join("host.sock");
    serve_github_token(&socket, outcome);
    (dir, socket)
}

/// What the session asks for its token with `TDDY_SOCKET` naming `socket`.
fn token_from(socket: Option<&Path>) -> Result<String, String> {
    install_the_ports();
    match socket {
        Some(socket) => std::env::set_var("TDDY_SOCKET", socket),
        None => std::env::remove_var("TDDY_SOCKET"),
    }
    let token = github_token_for_session();
    std::env::remove_var("TDDY_SOCKET");
    token
}

#[test]
#[serial]
fn the_agent_receives_the_token_the_session_host_resolved() {
    // Given a session host whose project resolves to a token
    let (_dir, socket) = a_session_host_answering(Ok("ghp_project_account".to_string()));

    // When the PR tools ask for the credential
    let token = token_from(Some(&socket));

    // Then it is that token
    assert_eq!(token, Ok("ghp_project_account".to_string()));
}

#[test]
#[serial]
fn a_refusal_reaches_the_agent_in_the_hosts_own_words() {
    // Given a session host whose project assigns no account
    let reason = "this project has no github account assigned; assign one to the project";
    let (_dir, socket) = a_session_host_answering(Err(reason.to_string()));

    // When the PR tools ask for the credential
    let token = token_from(Some(&socket));

    // Then the agent is told why, not that authentication failed
    assert_eq!(token, Err(reason.to_string()));
}

/// What a caller builds from the session's token: the client is the caller's to name.
#[derive(Debug, PartialEq)]
struct AClient(String);

#[test]
#[serial]
fn a_refusal_stops_the_github_client_from_being_built() {
    // Given a session host that refuses
    let (_dir, socket) = a_session_host_answering(Err("no account assigned".to_string()));

    // When a client for the repository is requested
    let api = token_from(Some(&socket)).map(AClient);

    // Then there is none, and the reason is the host's
    assert_eq!(api.err(), Some("no account assigned".to_string()));
}

#[test]
#[serial]
fn a_host_that_resolves_a_token_yields_a_client() {
    // Given a session host whose project resolves to a token
    let (_dir, socket) = a_session_host_answering(Ok("ghp_project_account".to_string()));

    // When a client for the repository is requested
    let api = token_from(Some(&socket)).map(AClient);

    // Then the builder was handed the host's token
    assert_eq!(api, Ok(AClient("ghp_project_account".to_string())));
}

#[test]
#[serial]
fn without_a_session_socket_there_is_no_token_even_when_the_environment_holds_one() {
    // Given GITHUB_TOKEN exported where the tools run
    std::env::set_var("GITHUB_TOKEN", "ghp_from_the_environment");
    std::env::set_var("GH_TOKEN", "ghp_from_the_environment");

    // When there is no session socket to ask
    let token = token_from(None);

    // Then the environment rescued nothing, and the error names TDDY_SOCKET
    let error = token.expect_err("no host, no token");
    assert!(error.contains("TDDY_SOCKET"), "got: {error}");
}

#[test]
#[serial]
fn a_socket_nobody_listens_on_is_an_error_not_an_empty_token() {
    // Given a socket path with no host behind it
    let dir = tempfile::tempdir().expect("a temporary directory");

    // When the PR tools ask for the credential
    let token = token_from(Some(&dir.path().join("absent.sock")));

    // Then it fails to connect
    assert!(token.is_err());
}

/// The PR tool relays the session host's refusal to the agent instead of a generic
/// authentication failure: the host's words name what to change.
#[tokio::test(flavor = "multi_thread")]
#[serial]
async fn github_create_pull_request_returns_the_session_hosts_refusal_to_the_agent() {
    // Given a session host whose project assigns no account, reached over TDDY_SOCKET
    let reason = "this project has no github account assigned; assign one in its settings";
    let (_dir, socket) = a_session_host_answering(Err(reason.to_string()));
    std::env::set_var("TDDY_SOCKET", &socket);
    std::env::set_var("GITHUB_TOKEN", "ghp_from_the_environment");

    // When the agent calls the create-pull-request tool
    let result = PermissionServer::new(tddy_fs_testing::disk_fs(), Default::default())
        .call_tool_by_name(
            "github_create_pull_request",
            serde_json::json!({
                "owner": "acme",
                "repo": "repo",
                "title": "t",
                "head": "h",
                "base": "b",
                "body": "b",
            }),
        )
        .await
        .expect("the tool is known");
    std::env::remove_var("TDDY_SOCKET");

    // Then the agent reads the host's reason
    let parsed: serde_json::Value = serde_json::from_str(&result).expect("the tool answers JSON");
    assert_eq!(parsed["error"], reason);
}
