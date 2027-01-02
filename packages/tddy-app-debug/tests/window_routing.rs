//! Acceptance tests: the operator's dashboard windows attach to their daemon, are attested by the
//! transport they arrived on, and are only ever reached on behalf of a session of the same OS user
//! (`#app-debug` n1, PRD § The windows, threats T5, T6, T12).

mod support;

use support::{
    a_daemon_hosting_tddy_coder, agent_token_for, OPERATOR, OPERATOR_TOKEN, OTHER_USERS_TOKEN,
    TDDY_CODER_SESSION,
};
use tddy_app_debug::api::admission::ToolCall;
use tddy_app_debug::api::audit_outcome::AuditOutcome;
use tddy_app_debug::AppDebugServiceImpl;
use tddy_rpc::{Code, Request, RequestMetadata, RequestTransport};
use tddy_service_interface::proto::app_debug::{
    app_debug_frame::Frame, AppDebugService, AttachWindowRequest, Availability, WindowTarget,
};
use tokio_stream::StreamExt;

/// The page's own description of itself — deliberately claiming to be a desktop webview, so a test
/// can tell an attested target from a claimed one.
fn a_page_claiming_to_be_the_desktop() -> AttachWindowRequest {
    AttachWindowRequest {
        session_token: OPERATOR_TOKEN.to_string(),
        user_agent: "Tddy Desktop (Tauri)".to_string(),
        page_path: "/".to_string(),
        capabilities: vec!["list".to_string()],
    }
}

async fn attach_over(
    service: &AppDebugServiceImpl,
    transport: RequestTransport,
    request: AttachWindowRequest,
) -> Result<Availability, tddy_rpc::Status> {
    let mut stream = service
        .attach_window(Request::with_metadata(
            request,
            RequestMetadata::over(transport),
        ))
        .await?
        .into_inner();
    let frame = stream
        .next()
        .await
        .expect("an attached window is told its availability first")?;
    match frame.frame {
        Some(Frame::Availability(availability)) => Ok(availability),
        other => panic!("the first frame must be Availability, was {other:?}"),
    }
}

#[tokio::test]
async fn the_target_is_taken_from_the_transport_not_the_page() {
    // Given the daemon's app debug service
    let daemon = a_daemon_hosting_tddy_coder().start();
    let service = daemon.tools.service();

    // When the same page attaches over HTTP and over the in-process IPC bridge
    let over_http = attach_over(
        &service,
        RequestTransport::Http,
        a_page_claiming_to_be_the_desktop(),
    )
    .await
    .expect("a browser tab attaches over HTTP");
    let over_ipc = attach_over(
        &service,
        RequestTransport::InProcess,
        a_page_claiming_to_be_the_desktop(),
    )
    .await
    .expect("the desktop webview attaches over its IPC bridge");

    // Then each is the target its transport attests, whatever the page claimed
    assert_eq!(
        (over_http.target(), over_ipc.target()),
        (WindowTarget::Browser, WindowTarget::Desktop)
    );
    assert!(over_http.on && over_ipc.on);
    assert_ne!(over_http.window_id, over_ipc.window_id);

    // And no other transport can attach a window at all
    for transport in [
        RequestTransport::LiveKit,
        RequestTransport::UnixSocket,
        RequestTransport::Pipe,
    ] {
        let refused = attach_over(&service, transport, a_page_claiming_to_be_the_desktop())
            .await
            .expect_err("only HTTP and the in-process bridge may attach a window");
        assert_eq!(refused.code, Code::FailedPrecondition, "{transport:?}");
    }
}

#[tokio::test]
async fn an_agent_token_cannot_attach_a_window() {
    // Given the daemon's app debug service
    let daemon = a_daemon_hosting_tddy_coder().start();
    let service = daemon.tools.service();

    // When a session's agent tries to attach a window of its own with its token
    let refused = attach_over(
        &service,
        RequestTransport::Http,
        AttachWindowRequest {
            session_token: agent_token_for(TDDY_CODER_SESSION),
            ..a_page_claiming_to_be_the_desktop()
        },
    )
    .await
    .expect_err("an agent must not attach a window");

    // Then it is refused, and the refusal is audited as the agent's
    assert_eq!(refused.code, Code::PermissionDenied);
    let audited = daemon
        .tools
        .audit()
        .latest(1)
        .expect("the audit trail is readable")
        .remove(0);
    assert_eq!(
        (
            audited.phase,
            audited.principal.as_str(),
            audited.login.as_str()
        ),
        (AuditOutcome::Refused, "agent", OPERATOR)
    );
    assert_eq!(audited.reason, refused.message);
}

#[tokio::test]
async fn list_windows_returns_only_windows_of_the_sessions_os_user() {
    // Given the operator's tab and another user's tab, both attached over HTTP
    let daemon = a_daemon_hosting_tddy_coder().start();
    let service = daemon.tools.service();
    let operators = attach_over(
        &service,
        RequestTransport::Http,
        a_page_claiming_to_be_the_desktop(),
    )
    .await
    .expect("the operator's tab attaches");
    attach_over(
        &service,
        RequestTransport::Http,
        AttachWindowRequest {
            session_token: OTHER_USERS_TOKEN.to_string(),
            ..a_page_claiming_to_be_the_desktop()
        },
    )
    .await
    .expect("the other user's tab attaches");
    // and the operator switched their session on
    daemon.operator_sets_grant(TDDY_CODER_SESSION, true).await;

    // When the session's agent asks which windows it can reach
    let gate = daemon.tools.gate();
    let admitted = gate
        .decide(&ToolCall {
            session_token: agent_token_for(TDDY_CODER_SESSION),
            session_id: TDDY_CODER_SESSION.to_string(),
            tool: "AppDebugListWindows".to_string(),
            args_json: "{}".to_string(),
            daemon_instance_id: String::new(),
            local_daemon_instance_id: "this-daemon".to_string(),
            window_id: None,
        })
        .await
        .expect("a granted session's agent is admitted");
    let windows: Vec<String> = gate
        .windows_for(&admitted)
        .into_iter()
        .map(|window| window.window_id)
        .collect();

    // Then only the operator's own window is listed
    assert_eq!(windows, vec![operators.window_id]);
}
