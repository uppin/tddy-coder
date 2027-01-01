//! A gRPC client sends intents and receives the events of a presenter running a real TDD recipe.

mod support;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use tokio::sync::broadcast;
use tonic::transport::Server;
use tonic::Request;

use tddy_agent_backend::stub_shared_backend;
use tddy_presenter::{Presenter, PresenterHandle};
use tddy_service::TddyRemoteService;
use tddy_service_interface::gen::server_message;
use tddy_service_interface::gen::tddy_remote_client::TddyRemoteClient;
use tddy_service_interface::gen::tddy_remote_server::TddyRemoteServer;
use tddy_service_interface::gen::{client_message, ClientMessage, SubmitFeatureInput};
use tddy_workflow_recipes::TddRecipe;

use support::a_workflow_host;

/// Spawn a gRPC server on an ephemeral port. Returns the endpoint URL
/// and the server's JoinHandle. Yields once to let the server start.
async fn spawn_server(
    router: tonic::transport::server::Router,
) -> (
    String,
    tokio::task::JoinHandle<Result<(), tonic::transport::Error>>,
) {
    let listener = tokio::net::TcpListener::bind("[::1]:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let endpoint = format!("http://[::1]:{}", port);

    let handle = tokio::spawn(async move {
        router
            .serve_with_incoming(tokio_stream::wrappers::TcpListenerStream::new(listener))
            .await
    });

    tokio::task::yield_now().await;
    (endpoint, handle)
}

/// Spawn a gRPC server on an ephemeral port and return a connected client.
async fn spawn_server_and_connect(
    router: tonic::transport::server::Router,
) -> TddyRemoteClient<tonic::transport::Channel> {
    let (endpoint, _handle) = spawn_server(router).await;
    TddyRemoteClient::connect(endpoint).await.unwrap()
}

#[tokio::test]
async fn submit_feature_input_triggers_goal_started_and_mode_changed() {
    // Given — a Presenter with StubBackend running in a background thread, wired to a live gRPC server
    let (event_tx, _) = broadcast::channel(256);
    let (intent_tx, intent_rx) = mpsc::channel();
    let handle = PresenterHandle {
        event_tx: event_tx.clone(),
        intent_tx: intent_tx.clone(),
    };

    let tddy_data_dir =
        std::env::temp_dir().join(format!("tddy-service-test-home-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&tddy_data_dir).unwrap();
    let mut presenter = Presenter::new(
        "stub",
        "opus",
        Arc::new(TddRecipe::new(
            tddy_session_worktree::git_session_worktree_setup(
                tddy_workspace_bins::git_stub::git_program(),
                tddy_git_testing::no_git_plumbing(),
                tddy_fs_testing::disk_fs(),
            ),
            tddy_fs_testing::disk_fs(),
        )),
        tddy_data_dir,
        a_workflow_host(),
    )
    .with_broadcast(event_tx)
    .with_intent_sender(intent_tx);
    let backend = stub_shared_backend();
    let output_dir = std::env::temp_dir().join("tddy-service-test");
    std::fs::create_dir_all(&output_dir).unwrap();
    presenter.start_workflow(
        backend, output_dir, None, None, None, None, false, None, None, None,
    );

    let shutdown = AtomicBool::new(false);
    let shutdown_clone = std::sync::Arc::new(shutdown);
    let presenter_handle = thread::spawn({
        let shutdown = shutdown_clone.clone();
        move || {
            for _ in 0..500 {
                if shutdown.load(Ordering::Relaxed) {
                    break;
                }
                while let Ok(intent) = intent_rx.try_recv() {
                    presenter.handle_intent(intent);
                }
                presenter.poll_workflow();
                thread::sleep(Duration::from_millis(10));
            }
        }
    });

    let service = TddyRemoteService::new(handle);
    let router = Server::builder().add_service(TddyRemoteServer::new(service));
    let mut client = spawn_server_and_connect(router).await;

    // When — streaming a SubmitFeatureInput intent to the server
    let request = async_stream::stream! {
        yield ClientMessage {
            intent: Some(client_message::Intent::SubmitFeatureInput(
                SubmitFeatureInput {
                    text: "test feature".to_string(),
                },
            )),
        };
    };
    let mut stream = client
        .stream(Request::new(request))
        .await
        .unwrap()
        .into_inner();

    // Then — the event stream eventually emits both GoalStarted and ModeChanged
    let mut events = Vec::new();
    for _ in 0..50 {
        match tokio::time::timeout(Duration::from_millis(200), stream.message()).await {
            Ok(Ok(Some(msg))) => {
                if let Some(event) = msg.event {
                    events.push(event);
                    let has_goal = events
                        .iter()
                        .any(|e| matches!(e, server_message::Event::GoalStarted(_)));
                    let has_mode = events
                        .iter()
                        .any(|e| matches!(e, server_message::Event::ModeChanged(_)));
                    if has_goal && has_mode {
                        break;
                    }
                }
            }
            Ok(Ok(None)) => break,
            _ => {}
        }
    }

    shutdown_clone.store(true, Ordering::Relaxed);
    let _ = presenter_handle.join();

    let has_goal_started = events
        .iter()
        .any(|e| matches!(e, server_message::Event::GoalStarted(_)));
    let has_mode_changed = events
        .iter()
        .any(|e| matches!(e, server_message::Event::ModeChanged(_)));

    assert!(
        has_goal_started,
        "Expected GoalStarted event, got: {:?}",
        events
    );
    assert!(
        has_mode_changed,
        "Expected ModeChanged event, got: {:?}",
        events
    );
}
