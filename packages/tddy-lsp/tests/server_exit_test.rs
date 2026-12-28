//! A language server that goes away says so to everyone waiting on it.
//!
//! A request in flight when the server died was never failed: its place in the client's pending map
//! stayed, so the caller waited out its own timeout and reported a server that was still indexing.
//! rust-analyzer panicking mid-load was read that way for three minutes. Driven against the
//! deterministic `fake_lsp`.

#![cfg(unix)]

use std::sync::Arc;
use std::time::Duration;

use serde_json::json;
use tddy_lsp::client::{LspClient, NotificationEvent};
use tddy_lsp::{LanguageId, LaunchSpec, LspAllowList, LspError, LspKey, LspRegistry};
use tddy_task_contract::MemTasks;

/// Longer than any test waits, so that a request ends only because the client ended it.
const A_PATIENT_CALLER: Duration = Duration::from_secs(300);

/// How long the client gets to say that its server is gone.
const PROMPTLY: Duration = Duration::from_secs(10);

/// What `fake_lsp` writes to stderr before `tddy/dies` ends it.
const THE_SERVERS_LAST_WORDS: &str = "thread 'LspServer' panicked: a file has no source root";

struct AStartedServer {
    client: Arc<LspClient>,
    /// Holds the server's task for as long as the test runs.
    _registry: LspRegistry,
}

async fn a_started_server() -> AStartedServer {
    let spec = LaunchSpec::new(tddy_workspace_bins::absolute_program(env!(
        "CARGO_BIN_EXE_fake_lsp"
    )));
    let mut allow = LspAllowList::new();
    allow.allow(LanguageId::RUST, spec);
    let registry = LspRegistry::new(allow, Arc::new(MemTasks::new()), Duration::from_secs(60));
    let client = registry
        .get_or_spawn(LspKey {
            root: std::env::temp_dir(),
            language: LanguageId::RUST,
        })
        .await
        .expect("the fake server starts")
        .client
        .clone();
    client.set_request_timeout(A_PATIENT_CALLER);
    AStartedServer {
        client,
        _registry: registry,
    }
}

/// How the request for `method` ended, which it must do promptly.
async fn the_end_of(client: &LspClient, method: &str) -> Result<serde_json::Value, LspError> {
    tokio::time::timeout(PROMPTLY, client.request_raw(method, json!({})))
        .await
        .unwrap_or_else(|_| panic!("`{method}` was still waiting on a server that had gone"))
}

/// What the refusal of a request to a server that has gone says happened to it.
fn what_happened_to_the_server(outcome: Result<serde_json::Value, LspError>) -> String {
    match outcome {
        Err(LspError::ServerExited(how)) => how,
        other => panic!("expected the request to fail with the server's exit, got {other:?}"),
    }
}

#[tokio::test]
async fn a_request_in_flight_when_the_server_dies_fails_at_once_naming_how_it_ended() {
    // Given a server that has come up
    let server = a_started_server().await;

    // When it dies with a request unanswered
    let outcome = the_end_of(&server.client, "tddy/dies").await;

    // Then the caller is told the exit status and the server's last words
    let how = what_happened_to_the_server(outcome);
    assert!(
        how.contains("exit status: 101") && how.contains(THE_SERVERS_LAST_WORDS),
        "{how}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn every_request_made_as_the_server_dies_fails_at_once() {
    // Given a server that has come up
    let server = a_started_server().await;

    // When requests keep arriving while it dies
    let asking = (0..200).map(|nth| {
        let client = Arc::clone(&server.client);
        tokio::spawn(async move {
            let method = if nth == 20 {
                "tddy/dies"
            } else {
                "tddy/neverAnswers"
            };
            tokio::time::sleep(Duration::from_micros(nth * 100)).await;
            what_happened_to_the_server(the_end_of(&client, method).await)
        })
    });
    let asking: Vec<_> = asking.collect();

    // Then each of them is told the server exited, and none is left waiting
    for request in asking {
        request.await.expect("the request ended");
    }
}

#[tokio::test]
async fn a_request_made_after_the_server_died_is_told_how_it_ended() {
    // Given a server that has died
    let server = a_started_server().await;
    what_happened_to_the_server(the_end_of(&server.client, "tddy/dies").await);

    // When it is asked something else
    let outcome = the_end_of(&server.client, "textDocument/documentSymbol").await;

    // Then that request says why nothing will answer it
    let how = what_happened_to_the_server(outcome);
    assert!(how.contains("exit status: 101"), "{how}");
}

#[tokio::test]
async fn a_server_that_closes_its_stdout_fails_the_requests_in_flight() {
    // Given a server that has come up
    let server = a_started_server().await;

    // When it closes the stream it answers on, and stays alive
    let outcome = the_end_of(&server.client, "tddy/closesItsStdout").await;

    // Then the caller is told that nothing more can be answered
    let how = what_happened_to_the_server(outcome);
    assert!(how.contains("closed its stdout"), "{how}");
}

#[tokio::test]
async fn a_subscriber_to_a_server_that_dies_is_told_the_stream_ended() {
    // Given a subscriber waiting on a server's notifications
    let server = a_started_server().await;
    let mut notifications = server.client.subscribe_notifications();

    // When the server dies
    what_happened_to_the_server(the_end_of(&server.client, "tddy/dies").await);

    // Then the subscriber is told there will be no more
    let heard = tokio::time::timeout(PROMPTLY, async {
        loop {
            if let NotificationEvent::Ended = notifications.recv().await {
                return;
            }
        }
    })
    .await;
    assert!(heard.is_ok(), "the subscriber was left waiting");
}
