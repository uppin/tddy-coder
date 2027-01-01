//! The browser-facing PR-Stack Chat Screen must reach the Presenter over `MultiRpcService` (the
//! LiveKit transport), not just the plain gRPC port. Mirrors
//! `tddy_remote_over_grpc_acceptance.rs`, but drives the bidi stream through
//! `RpcBridge::start_bidi_stream` instead of a tonic server — this is the actual serving path a
//! LiveKit `MultiRpcService` entry uses, and the one that was previously missing `TddyRemote`
//! entirely (see `run_daemon`'s `livekit_entries` in tddy-coder/src/run.rs, which only registered
//! `TerminalService` and `LoopbackTunnelService`).

mod support;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use prost::Message;
use tokio::sync::broadcast;
use tokio::sync::mpsc as tokio_mpsc;

use tddy_agent_backend::stub_shared_backend;
use tddy_presenter::{Presenter, PresenterHandle};
use tddy_rpc::{RequestMetadata, ResponseBody, RpcMessage};
use tddy_service::TddyRemoteService;
use tddy_service_interface::gen::{
    client_message, server_message, ClientMessage, ServerMessage, SubmitFeatureInput,
};
use tddy_service_interface::proto::remote::TddyRemoteServer;
use tddy_workflow_recipes::TddRecipe;

use support::a_workflow_host;

#[tokio::test]
async fn submit_feature_input_over_the_livekit_transport_triggers_goal_started_and_mode_changed() {
    // Given — a Presenter with StubBackend running in a background thread, wired to a
    // TddyRemoteServer registered the same way a LiveKit MultiRpcService entry would use it
    // (not a tonic gRPC server)
    let (event_tx, _) = broadcast::channel(256);
    let (intent_tx, intent_rx) = mpsc::channel();
    let handle = PresenterHandle {
        event_tx: event_tx.clone(),
        intent_tx: intent_tx.clone(),
    };

    let tddy_data_dir = std::env::temp_dir().join(format!(
        "tddy-service-livekit-test-home-{}",
        uuid::Uuid::new_v4()
    ));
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
    let output_dir = std::env::temp_dir().join("tddy-service-livekit-test");
    std::fs::create_dir_all(&output_dir).unwrap();
    presenter.start_workflow(
        backend, output_dir, None, None, None, None, false, None, None, None,
    );

    let shutdown = AtomicBool::new(false);
    let shutdown_clone = Arc::new(shutdown);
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

    let bridge = tddy_rpc::RpcBridge::new(TddyRemoteServer::new(TddyRemoteService::new(handle)));

    // When — streaming a SubmitFeatureInput intent through the RpcBridge bidi entry point,
    // exactly as a LiveKit MultiRpcService dispatches an incoming data-channel RPC
    let (tx, rx) = tokio_mpsc::channel::<RpcMessage>(64);
    tx.send(RpcMessage {
        payload: ClientMessage {
            intent: Some(client_message::Intent::SubmitFeatureInput(
                SubmitFeatureInput {
                    text: "test feature".to_string(),
                },
            )),
        }
        .encode_to_vec(),
        metadata: RequestMetadata::over(tddy_rpc::RequestTransport::Direct),
    })
    .await
    .unwrap();
    drop(tx);

    let handle = bridge
        .start_bidi_stream(
            "tddy.v1.TddyRemote",
            "Stream",
            tddy_rpc::RequestMetadata::over(tddy_rpc::RequestTransport::Direct),
            rx,
        )
        .await
        .expect("start_bidi_stream should succeed");

    let mut output_rx = match handle.output {
        ResponseBody::Streaming(rx) => rx,
        ResponseBody::Complete(_) => panic!("expected Streaming"),
    };

    // Then — the event stream eventually emits both GoalStarted and ModeChanged, proving the
    // intent reached the real Presenter and its broadcast events came back out the same bidi
    // stream a LiveKit-connected browser would be reading
    let mut events = Vec::new();
    for _ in 0..50 {
        match tokio::time::timeout(Duration::from_millis(200), output_rx.recv()).await {
            Ok(Some(Ok(bytes))) => {
                let msg = ServerMessage::decode(&bytes[..]).expect("decode ServerMessage");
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
            Ok(Some(Err(_))) => {}
            Ok(None) => break,
            Err(_) => {}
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
