//! The terminal service over its `VirtualTuis` port: what it refuses, and what it forwards to the
//! virtual TUI it was given. The virtual TUI here is a script, so no presenter and no renderer run.

use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};

use pretty_assertions::assert_eq;
use prost::Message;
use tddy_rpc::{RequestMetadata, RequestTransport, RpcBridge, RpcMessage, Status};
use tddy_service::proto::terminal::{TerminalInput, TerminalServiceServer};
use tddy_service::TerminalServiceVirtualTui;
use tddy_tui_api::api::{VirtualTuiSession, VirtualTuis, VIRTUAL_TUI_REPAINT_REQUEST};
use tokio::sync::mpsc;

/// Opens the one session it was built with, once.
struct ScriptedVirtualTuis {
    session: Mutex<Option<VirtualTuiSession>>,
}

impl VirtualTuis for ScriptedVirtualTuis {
    fn open(&self) -> Option<VirtualTuiSession> {
        self.session.lock().unwrap().take()
    }
}

fn no_view() -> Arc<ScriptedVirtualTuis> {
    Arc::new(ScriptedVirtualTuis {
        session: Mutex::new(None),
    })
}

/// A virtual TUI that renders nothing, and the end at which its input arrives.
fn a_scripted_virtual_tui() -> (Arc<ScriptedVirtualTuis>, mpsc::Receiver<Vec<u8>>) {
    let (input_tx, input_rx) = mpsc::channel(64);
    let (_output_tx, output_rx) = mpsc::channel(64);
    let tuis = Arc::new(ScriptedVirtualTuis {
        session: Mutex::new(Some(VirtualTuiSession {
            input_tx,
            output_rx,
            shutdown: Arc::new(AtomicBool::new(false)),
        })),
    });
    (tuis, input_rx)
}

fn a_message(data: &[u8], request_snapshot: bool) -> TerminalInput {
    TerminalInput {
        data: data.to_vec(),
        request_snapshot,
    }
}

/// Streams `messages` into the service and then ends the input stream.
async fn stream_into(
    tuis: Arc<ScriptedVirtualTuis>,
    messages: Vec<TerminalInput>,
) -> Result<(), Status> {
    let (tx, rx) = mpsc::channel::<RpcMessage>(64);
    for message in messages {
        tx.send(RpcMessage {
            payload: message.encode_to_vec(),
            metadata: RequestMetadata::over(RequestTransport::Direct),
        })
        .await
        .unwrap();
    }
    let server = TerminalServiceServer::new(TerminalServiceVirtualTui::new(tuis));
    RpcBridge::new(server)
        .start_bidi_stream(
            "terminal.TerminalService",
            "StreamTerminalIO",
            RequestMetadata::over(RequestTransport::Direct),
            rx,
        )
        .await
        .map(|_| ())
}

async fn everything_forwarded(mut input_rx: mpsc::Receiver<Vec<u8>>) -> Vec<Vec<u8>> {
    let mut chunks = Vec::new();
    while let Some(chunk) = input_rx.recv().await {
        chunks.push(chunk);
    }
    chunks
}

#[tokio::test]
async fn a_stream_with_no_view_to_attach_to_is_refused() {
    // Given
    let tuis = no_view();

    // When
    let refusal = stream_into(tuis, vec![]).await;

    // Then
    assert_eq!(
        refusal.expect_err("a stream without a view").message,
        "connect_view not available"
    );
}

#[tokio::test]
async fn the_opening_snapshot_request_forwards_nothing() {
    // Given
    let (tuis, input_rx) = a_scripted_virtual_tui();

    // When
    stream_into(tuis, vec![a_message(b"", true)]).await.unwrap();

    // Then
    assert_eq!(everything_forwarded(input_rx).await, Vec::<Vec<u8>>::new());
}

#[tokio::test]
async fn a_later_snapshot_request_is_forwarded_after_the_messages_own_data() {
    // Given
    let (tuis, input_rx) = a_scripted_virtual_tui();

    // When
    stream_into(tuis, vec![a_message(b"a", false), a_message(b"b", true)])
        .await
        .unwrap();

    // Then
    assert_eq!(
        everything_forwarded(input_rx).await,
        vec![
            b"a".to_vec(),
            b"b".to_vec(),
            VIRTUAL_TUI_REPAINT_REQUEST.to_vec()
        ]
    );
}
