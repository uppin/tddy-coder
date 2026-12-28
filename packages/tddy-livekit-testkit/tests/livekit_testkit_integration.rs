//! Integration tests for LiveKitTestkit.
//!
//! Requires Docker. These tests spin up a LiveKit container via testcontainers
//! and are included in `cargo test` without any extra flags.

use std::collections::HashMap;
use std::net::TcpListener;

use anyhow::Result;
use pretty_assertions::assert_eq;
use serial_test::serial;
use tddy_livekit_testkit::{HostPorts, LiveKitTestkit};
use testcontainers::bollard::query_parameters::ListContainersOptionsBuilder;
use testcontainers::core::client::docker_client_instance;

const TEST_ROOM: &str = "test-room";
const TEST_IDENTITY: &str = "test-participant";

#[tokio::test]
#[serial]
async fn livekit_testkit_starts_container_and_returns_ws_url() -> Result<()> {
    // Given a LiveKit testcontainer started via LiveKitTestkit
    let livekit = LiveKitTestkit::start().await?;

    // When querying the WebSocket URL
    let url = livekit.get_ws_url();

    // Then it is a valid ws://127.0.0.1:PORT URL
    assert!(
        url.starts_with("ws://127.0.0.1:"),
        "URL should be ws://127.0.0.1:PORT, got {}",
        url
    );
    assert!(
        url.len() > "ws://127.0.0.1:".len(),
        "URL should include port"
    );
    Ok(())
}

#[tokio::test]
#[serial]
async fn livekit_testkit_generates_valid_token() -> Result<()> {
    // Given a running LiveKit testcontainer
    let livekit = LiveKitTestkit::start().await?;

    // When generating a JWT token for a room and identity
    let token = livekit.generate_token(TEST_ROOM, TEST_IDENTITY)?;

    // Then the token is a non-empty JWT with dots
    assert!(!token.is_empty(), "Token should not be empty");
    assert!(token.contains('.'), "JWT should contain dots");
    Ok(())
}

/// How many containers for `ports` Docker knows, running or not.
async fn containers_on(ports: HostPorts) -> Result<usize> {
    let named = HashMap::from([("name", vec![format!("{}-", ports.container_name_stem())])]);
    let all = ListContainersOptionsBuilder::new()
        .all(true)
        .filters(&named)
        .build();
    let containers = docker_client_instance()
        .await?
        .list_containers(Some(all))
        .await?;
    Ok(containers.len())
}

#[tokio::test(flavor = "multi_thread")]
#[serial]
async fn a_running_testkit_has_one_container_named_after_its_port() -> Result<()> {
    let ports = HostPorts::free();

    let _livekit = LiveKitTestkit::start_on(ports).await?;

    assert_eq!(containers_on(ports).await?, 1);
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
#[serial]
async fn a_start_that_fails_on_a_taken_port_leaves_no_container_behind() -> Result<()> {
    // Given a port another program listens on
    let ports = HostPorts::free();
    let _holder = TcpListener::bind(("0.0.0.0", ports.ws))?;

    // When
    let refusal = LiveKitTestkit::start_on(ports)
        .await
        .err()
        .expect("Docker cannot publish a taken port");

    // Then the error still says what was wrong, and nothing is left
    assert!(
        format!("{refusal:#}").contains(&ports.ws.to_string()),
        "names the port: {refusal:#}"
    );
    assert_eq!(containers_on(ports).await?, 0);
    Ok(())
}
