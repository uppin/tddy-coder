//! `tddy-coder --stdio` serves its remote control on its own stdin and stdout, beside gRPC and not instead of it.
//!
//! The rig reads the child's stdout as RPC frames only, so a stray write there (a log line, terminal output, a plain-mode
//! prompt) fails these tests.

use pretty_assertions::assert_eq;
use tddy_e2e_coder::a_coder;

#[tokio::test]
async fn submits_a_feature_input_over_stdio_and_receives_a_goal_started_event() {
    // Given
    let mut coder = a_coder().stdio_only().start().await;
    let mut remote = coder.remote_over_stdio();

    // When
    remote.submit_feature("Build auth").await;

    // Then
    assert_eq!(remote.started_goal().await, "prompting");
}

#[tokio::test]
async fn serves_grpc_and_stdio_concurrently_from_the_same_process() {
    // Given — the gRPC client has subscribed before the feature input is sent
    let mut coder = a_coder().start().await;
    let mut over_grpc = coder.remote_over_grpc().await;
    let mut over_stdio = coder.remote_over_stdio();

    // When
    over_stdio.submit_feature("Build auth").await;

    // Then
    assert_eq!(over_stdio.started_goal().await, "prompting");
    assert_eq!(over_grpc.started_goal().await, "prompting");
}
