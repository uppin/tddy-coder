//! A relay whose program registered no session-action engine refuses `list-actions` and
//! `invoke-action` and says why. A file of its own: the engine slot is one per process, and no
//! test here may fill it.

use std::sync::Arc;

use serde_json::{json, Value};
use tddy_rpc::{RpcMessage, RpcResult, RpcService};
use tddy_toolcall::toolcall::ToolcallRpcService;

/// The relay's answer to one `request` of the RPC `method`, in a process with no engine.
async fn an_answer_without_an_engine(method: &str, request: Value) -> Value {
    let (tx, _rx) = std::sync::mpsc::sync_channel(1);
    let service = ToolcallRpcService::new(
        tx,
        Arc::new(None),
        Arc::new(None),
        Arc::new(std::env::temp_dir()),
    );
    let message = RpcMessage::new(
        serde_json::to_vec(&request).unwrap(),
        tddy_rpc::RequestMetadata::over(tddy_rpc::RequestTransport::Direct),
    );
    let RpcResult::Unary(Ok(bytes)) = service
        .handle_rpc("tddy.toolcall.ToolcallService", method, &message)
        .await
    else {
        panic!("expected a unary answer to {method}");
    };
    serde_json::from_slice(&bytes).unwrap()
}

#[tokio::test]
async fn list_actions_is_refused_naming_the_missing_registration() {
    // Given a relay with no engine
    // When listing actions
    let answer = an_answer_without_an_engine("ListActions", json!({"type": "list-actions"})).await;

    // Then it is refused, naming what the wiring must call
    assert_eq!(answer["status"], "error");
    assert!(
        answer["message"]
            .as_str()
            .unwrap()
            .contains("register_session_action_engine"),
        "{answer}"
    );
}

#[tokio::test]
async fn invoke_action_is_refused_naming_the_missing_registration() {
    // Given a relay with no engine
    // When invoking an action
    let answer = an_answer_without_an_engine(
        "InvokeAction",
        json!({"type": "invoke-action", "action": "build", "data": "{}"}),
    )
    .await;

    // Then it is refused with exit code 1, naming what the wiring must call
    assert_eq!(answer["status"], "error");
    assert_eq!(answer["exit_code"], 1);
    assert!(
        answer["message"]
            .as_str()
            .unwrap()
            .contains("register_session_action_engine"),
        "{answer}"
    );
}
