//! What the binary's wiring serves on the coder's web port and in its room, and that the open token
//! service it hands the coder keeps its identity refusals. In memory: the real services, no LiveKit
//! server and no process.

use std::sync::Arc;
use std::time::Duration;

use pretty_assertions::assert_eq;
use prost::Message;
use tddy_coder::participant_host::SessionParticipantHost;
use tddy_coder::rpc_surfaces::{RoomSurface, RpcSurfaces, WebSignIn};
use tddy_coder_cli::{LiveKitParticipantHost, ServiceSurfaces};
use tddy_rpc::{
    Code, MultiRpcService, RequestMetadata, RequestTransport, RpcMessage, RpcResult, RpcService,
    ServiceEntry, Status,
};
use tddy_service::proto::auth::{ExchangeCodeRequest, GetAuthUrlRequest, GetAuthUrlResponse};
use tddy_service::proto::token::{
    GenerateTokenRequest, GenerateTokenResponse, RefreshTokenRequest, RefreshTokenResponse,
};

const REFLECTION: &str = "grpc.reflection.v1.ServerReflection";
const CALLBACK_URL: &str = "http://127.0.0.1:8899/auth/callback";

fn the_surfaces() -> ServiceSurfaces {
    ServiceSurfaces::new(tddy_fs_testing::disk_fs())
}

fn a_stub_sign_in() -> WebSignIn<'static> {
    WebSignIn::Stub {
        client_id: "stub-client-id",
        codes: Some("test-code:octocat"),
        callback_url: Some(CALLBACK_URL.to_string()),
    }
}

/// Stands for a service the caller hands the surface; it answers nothing.
struct StandIn;

#[async_trait::async_trait]
impl RpcService for StandIn {
    async fn handle_rpc(&self, _service: &str, _method: &str, _message: &RpcMessage) -> RpcResult {
        RpcResult::Unary(Err(Status::unimplemented("stand-in")))
    }
}

fn a_stand_in(name: &'static str) -> ServiceEntry {
    ServiceEntry {
        name,
        service: Arc::new(StandIn),
    }
}

fn a_room(token_service: Option<ServiceEntry>) -> RoomSurface {
    RoomSurface {
        views: Arc::new(|| None),
        mouse: false,
        on_terminal_output: Arc::new(|_| {}),
        token_service,
        session: vec![a_stand_in("session.StandIn")],
    }
}

fn a_message(request: impl Message) -> RpcMessage {
    RpcMessage::new(
        request.encode_to_vec(),
        RequestMetadata::over(RequestTransport::Direct),
    )
}

async fn call<Response: Message + Default>(
    service: &dyn RpcService,
    name: &str,
    method: &str,
    request: impl Message,
) -> Result<Response, Status> {
    match service.handle_rpc(name, method, &a_message(request)).await {
        RpcResult::Unary(reply) => {
            reply.map(|bytes| Response::decode(&bytes[..]).expect("a decodable response"))
        }
        RpcResult::ServerStream(_) => panic!("{name}/{method} is unary"),
    }
}

async fn auth_url(web: &MultiRpcService) -> GetAuthUrlResponse {
    call(web, "auth.AuthService", "GetAuthUrl", GetAuthUrlRequest {})
        .await
        .expect("the stub issues an authorize URL")
}

#[test]
fn a_web_port_with_no_sign_in_and_no_token_service_serves_echo_and_reflection() {
    // When
    let web = the_surfaces().web(None, None);

    // Then
    assert_eq!(web.service_names(), vec!["test.EchoService", REFLECTION]);
}

#[test]
fn a_web_port_with_a_sign_in_also_serves_the_auth_service() {
    // When
    let web = the_surfaces().web(Some(a_stub_sign_in()), None);

    // Then
    assert_eq!(
        web.service_names(),
        vec!["test.EchoService", "auth.AuthService", REFLECTION]
    );
}

#[test]
fn a_web_port_with_a_token_service_serves_it_after_echo() {
    // When
    let web = the_surfaces().web(None, Some(a_stand_in("token.TokenService")));

    // Then
    assert_eq!(
        web.service_names(),
        vec!["test.EchoService", "token.TokenService", REFLECTION]
    );
}

#[test]
fn a_web_port_with_both_serves_the_token_service_before_the_auth_service() {
    // When
    let web = the_surfaces().web(
        Some(a_stub_sign_in()),
        Some(a_stand_in("token.TokenService")),
    );

    // Then
    assert_eq!(
        web.service_names(),
        vec![
            "test.EchoService",
            "token.TokenService",
            "auth.AuthService",
            REFLECTION
        ]
    );
}

#[test]
fn a_room_without_a_token_service_serves_terminal_tunnel_session_and_presenter_views() {
    // When
    let room = the_surfaces().room(a_room(None));

    // Then
    assert_eq!(
        room.service_names(),
        vec![
            "terminal.TerminalService",
            "loopback_tunnel.LoopbackTunnelService",
            "session.StandIn",
            "tddy.v1.TddyRemote",
            "tddy.acp.v1.AcpService",
            REFLECTION
        ]
    );
}

#[test]
fn a_room_with_a_token_service_serves_it_after_the_terminal() {
    // When
    let room = the_surfaces().room(a_room(Some(a_stand_in("token.TokenService"))));

    // Then
    assert_eq!(
        room.service_names(),
        vec![
            "terminal.TerminalService",
            "token.TokenService",
            "loopback_tunnel.LoopbackTunnelService",
            "session.StandIn",
            "tddy.v1.TddyRemote",
            "tddy.acp.v1.AcpService",
            REFLECTION
        ]
    );
}

#[tokio::test]
async fn the_web_sign_in_completes_no_login() {
    // Given a web sign-in that knows a code, and a state it issued
    let web = the_surfaces().web(Some(a_stub_sign_in()), None);
    let state = auth_url(&web).await.state;

    // When the code is exchanged
    let refusal = call::<GetAuthUrlResponse>(
        &web,
        "auth.AuthService",
        "ExchangeCode",
        ExchangeCodeRequest {
            code: "test-code".to_string(),
            state,
        },
    )
    .await
    .expect_err("a sign-in without a signer issues no session");

    // Then
    assert_eq!(refusal.code, Code::FailedPrecondition);
}

#[tokio::test]
async fn the_web_sign_in_sends_the_browser_to_the_stub_callback_url() {
    // Given
    let web = the_surfaces().web(Some(a_stub_sign_in()), None);

    // When
    let issued = auth_url(&web).await;

    // Then
    assert_eq!(
        issued.authorize_url,
        format!("{CALLBACK_URL}?code=test-code&state={}", issued.state)
    );
}

fn the_open_token_service() -> ServiceEntry {
    LiveKitParticipantHost
        .open_token_service(
            "devkey",
            "a-secret-long-enough-to-sign",
            Duration::from_secs(120),
        )
        .expect("the LiveKit host mints room tokens")
}

/// The lifetime of the token `method` minted for `identity`, or why it refused.
async fn minted_lifetime(method: &str, identity: &str) -> Result<u64, Code> {
    let entry = the_open_token_service();
    let room = "tddy-lobby".to_string();
    let identity = identity.to_string();
    let minted = if method == "GenerateToken" {
        call::<GenerateTokenResponse>(
            &*entry.service,
            entry.name,
            method,
            GenerateTokenRequest {
                room,
                identity,
                session_token: String::new(),
            },
        )
        .await
        .map(|reply| (reply.token, reply.ttl_seconds))
    } else {
        call::<RefreshTokenResponse>(
            &*entry.service,
            entry.name,
            method,
            RefreshTokenRequest {
                room,
                identity,
                session_token: String::new(),
            },
        )
        .await
        .map(|reply| (reply.token, reply.ttl_seconds))
    };
    minted
        .map(|(token, ttl_seconds)| {
            assert!(!token.is_empty(), "a minted token is not empty");
            ttl_seconds
        })
        .map_err(|status| status.code)
}

#[tokio::test]
async fn the_open_token_service_refuses_a_daemon_identity() {
    for method in ["GenerateToken", "RefreshToken"] {
        assert_eq!(
            minted_lifetime(method, "daemon-udoo").await,
            Err(Code::PermissionDenied),
            "{method}"
        );
    }
}

#[tokio::test]
async fn the_open_token_service_refuses_a_bare_identity_discovery_could_take_for_a_daemon() {
    for method in ["GenerateToken", "RefreshToken"] {
        assert_eq!(
            minted_lifetime(method, "evil-host").await,
            Err(Code::PermissionDenied),
            "{method}"
        );
    }
}

#[tokio::test]
async fn the_open_token_service_mints_a_client_identity_for_the_lifetime_asked_for() {
    for method in ["GenerateToken", "RefreshToken"] {
        assert_eq!(
            minted_lifetime(method, "web-alice").await,
            Ok(120),
            "{method}"
        );
    }
}
