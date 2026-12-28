//! The two scheduled-shutdown REST calls the real `CoderRestClient` sends a Coder deployment:
//! `PUT /api/v2/workspaces/{id}/ttl {ttl_ms|null}` and `PUT /api/v2/workspaces/{id}/extend
//! {deadline}`, with the deadline encoded the way Coder reads one — an RFC3339 UTC string — and a
//! refusal answered in Coder's own words.
//!
//! The deployment is a loopback HTTP stub that records every request and answers with the status
//! and body a test gives it.
//!
//! Feature: docs/ft/daemon/1-WIP/PRD-2026-12-04-host-roster-coder-schedule.md

use std::sync::{Arc, Mutex};

use axum::extract::State;
use axum::http::{StatusCode, Uri};
use axum::response::IntoResponse;
use axum::routing::put;
use axum::{Json, Router};
use pretty_assertions::assert_eq;
use serde_json::{json, Value};
use tddy_credentials_api::api::SecretString;
use tddy_host_service::coder_rest::{CoderRestClient, CoderRestError, CoderWorkspaceApi};
use tddy_host_service::coder_workspaces::CoderCredentials;

const WS_ID: &str = "0f7e2b8c-1b7a-4b6e-9a11-3c2d1e0f9a88";
const DEADLINE: u64 = 1_796_409_000_000;
const EIGHT_HOURS: u64 = 8 * 60 * 60 * 1000;

/// One request the deployment received: its path and its JSON body.
#[derive(Debug, Clone, PartialEq)]
struct ARequest {
    path: String,
    body: Value,
}

/// What the deployment answers with, until changed.
type AnAnswer = (StatusCode, Value);

/// The stubbed deployment: records what it receives, answers what it was given.
#[derive(Clone)]
struct ADeployment {
    received: Arc<Mutex<Vec<ARequest>>>,
    answer: Arc<Mutex<AnAnswer>>,
}

async fn a_received_request(
    State(deployment): State<ADeployment>,
    uri: Uri,
    Json(body): Json<Value>,
) -> impl IntoResponse {
    deployment.received.lock().unwrap().push(ARequest {
        path: uri.path().to_string(),
        body,
    });
    let (status, body) = deployment.answer.lock().unwrap().clone();
    (status, Json(body))
}

/// The stubbed deployment on a free loopback port, and what it has received so far.
struct AStub {
    url: String,
    received: Arc<Mutex<Vec<ARequest>>>,
    _server: tokio::task::JoinHandle<()>,
}

async fn a_deployment(answer: AnAnswer) -> AStub {
    let deployment = ADeployment {
        received: Arc::new(Mutex::new(Vec::new())),
        answer: Arc::new(Mutex::new(answer)),
    };
    let app = Router::new()
        .route("/api/v2/workspaces/{id}/ttl", put(a_received_request))
        .route("/api/v2/workspaces/{id}/extend", put(a_received_request))
        .with_state(deployment.clone());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("a free loopback port");
    let url = format!(
        "http://{}",
        listener.local_addr().expect("the bound address")
    );
    let server = tokio::spawn(async move {
        axum::serve(listener, app).await.expect("the stub serves");
    });
    AStub {
        url,
        received: deployment.received,
        _server: server,
    }
}

fn the_client() -> CoderRestClient {
    CoderRestClient::new(reqwest::Client::new())
}

fn the_credentials(url: &str) -> CoderCredentials {
    CoderCredentials::new(url, SecretString::new("session-token-ada".to_string()))
}

#[tokio::test]
async fn cancelling_auto_stop_puts_a_null_ttl_on_the_workspaces_ttl_endpoint() {
    // Given
    let deployment = a_deployment((StatusCode::OK, json!({}))).await;
    let client = the_client();

    // When
    client
        .put_ttl(&the_credentials(&deployment.url), WS_ID, None)
        .await
        .expect("auto-stop is turned off");

    // Then
    assert_eq!(
        deployment.received.lock().unwrap().clone(),
        vec![ARequest {
            path: format!("/api/v2/workspaces/{WS_ID}/ttl"),
            body: json!({ "ttl_ms": null }),
        }]
    );
}

#[tokio::test]
async fn setting_a_ttl_puts_its_milliseconds_on_the_workspaces_ttl_endpoint() {
    // Given
    let deployment = a_deployment((StatusCode::OK, json!({}))).await;
    let client = the_client();

    // When
    client
        .put_ttl(&the_credentials(&deployment.url), WS_ID, Some(EIGHT_HOURS))
        .await
        .expect("auto-stop is turned on");

    // Then
    assert_eq!(
        deployment.received.lock().unwrap().clone(),
        vec![ARequest {
            path: format!("/api/v2/workspaces/{WS_ID}/ttl"),
            body: json!({ "ttl_ms": EIGHT_HOURS }),
        }]
    );
}

#[tokio::test]
async fn extending_puts_the_deadline_as_an_rfc3339_utc_string_on_the_workspaces_extend_endpoint() {
    // Given
    let deployment = a_deployment((StatusCode::OK, json!({}))).await;
    let client = the_client();

    // When
    client
        .put_extend(&the_credentials(&deployment.url), WS_ID, DEADLINE)
        .await
        .expect("the deadline is moved");

    // Then
    assert_eq!(
        deployment.received.lock().unwrap().clone(),
        vec![ARequest {
            path: format!("/api/v2/workspaces/{WS_ID}/extend"),
            body: json!({ "deadline": "2026-12-04T18:30:00Z" }),
        }]
    );
}

#[tokio::test]
async fn a_deadline_with_milliseconds_is_encoded_to_the_millisecond() {
    // Given
    let deployment = a_deployment((StatusCode::OK, json!({}))).await;
    let client = the_client();

    // When
    client
        .put_extend(&the_credentials(&deployment.url), WS_ID, DEADLINE + 500)
        .await
        .expect("the deadline is moved");

    // Then
    assert_eq!(
        deployment.received.lock().unwrap().clone(),
        vec![ARequest {
            path: format!("/api/v2/workspaces/{WS_ID}/extend"),
            body: json!({ "deadline": "2026-12-04T18:30:00.500Z" }),
        }]
    );
}

#[tokio::test]
async fn a_coder_refusal_is_rejected_with_coders_message() {
    // Given — Coder refusing with its own words in a JSON body
    let deployment = a_deployment((
        StatusCode::BAD_REQUEST,
        json!({ "message": "new deadline is beyond the template's max deadline" }),
    ))
    .await;
    let client = the_client();

    // When
    let refused = client
        .put_extend(&the_credentials(&deployment.url), WS_ID, DEADLINE)
        .await
        .expect_err("Coder refuses the deadline");

    // Then
    assert_eq!(
        refused,
        CoderRestError::Rejected("new deadline is beyond the template's max deadline".to_string())
    );
}

#[tokio::test]
async fn an_unknown_workspace_is_not_found() {
    // Given
    let deployment = a_deployment((
        StatusCode::NOT_FOUND,
        json!({ "message": "Workspace not found" }),
    ))
    .await;
    let client = the_client();

    // When
    let refused = client
        .put_ttl(&the_credentials(&deployment.url), WS_ID, None)
        .await
        .expect_err("no such workspace");

    // Then
    assert!(
        matches!(refused, CoderRestError::NotFound(_)),
        "got {refused:?}"
    );
}

#[tokio::test]
async fn a_forbidden_call_is_rejected_with_coders_message() {
    // Given — Coder refusing with its own words in a JSON body
    let deployment = a_deployment((
        StatusCode::FORBIDDEN,
        json!({ "message": "you do not have permission to extend this workspace" }),
    ))
    .await;
    let client = the_client();

    // When
    let refused = client
        .put_extend(&the_credentials(&deployment.url), WS_ID, DEADLINE)
        .await
        .expect_err("the deployment refuses the call");

    // Then
    assert_eq!(
        refused,
        CoderRestError::Rejected("you do not have permission to extend this workspace".to_string())
    );
}

#[tokio::test]
async fn a_server_failure_is_unusable_naming_what_was_seen() {
    // Given — a deployment failing with a body that is not a refusal's message
    let deployment = a_deployment((
        StatusCode::INTERNAL_SERVER_ERROR,
        json!({ "detail": "internal error" }),
    ))
    .await;
    let client = the_client();

    // When
    let refused = client
        .put_ttl(&the_credentials(&deployment.url), WS_ID, None)
        .await
        .expect_err("the deployment failed");

    // Then
    assert_eq!(
        refused,
        CoderRestError::Unusable(
            "500 Internal Server Error: {\"detail\":\"internal error\"}".to_string()
        )
    );
}
