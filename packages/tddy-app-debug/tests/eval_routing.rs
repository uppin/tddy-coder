//! Unit tests: `run_eval` routes an approved eval by the window's target (`#app-debug` n5).
//!
//! A browser tab runs its approved script in the page (n3, unchanged); the Tddy Desktop webview
//! cannot compile it (its release CSP keeps `script-src 'self'`), so its script is started by the
//! native evaluator the host handed over, and the page answers the settled value over the request
//! path. A desktop window on a daemon without a native evaluator is refused before the operator
//! is asked.
//!
//! The call is admitted by hand — n1's gate is not what these tests are about — and the "page" is
//! the test, answering over the attach stream it holds.

mod support;

use support::{
    a_daemon_hosting_tddy_coder, RecordedNativeEvals, OPERATOR_OS_USER, OPERATOR_TOKEN,
    TDDY_CODER_PROJECT, TDDY_CODER_SESSION,
};
use tddy_app_debug::api::admission::{Admitted, Caller, Grant, Principal};
use tddy_app_debug::api::refusal::RefusalCode;
use tddy_app_debug::api::window::EvalCall;
use tddy_app_debug::run_eval;
use tddy_rpc::{Request, RequestMetadata, RequestTransport, Status};
use tddy_service_interface::proto::app_debug::{
    answer_request_request::Answer, app_debug_frame::Frame, eval_result::Outcome,
    window_request::Body, AnswerRequestRequest, AppDebugFrame, AppDebugService,
    AttachWindowRequest, EvalApproval, EvalResult,
};
use tokio_stream::Stream;

fn an_admitted_agent_call() -> Admitted {
    Admitted {
        caller: Caller {
            login: support::OPERATOR.to_string(),
            os_user: OPERATOR_OS_USER.to_string(),
            principal: Principal::Agent {
                session_id: TDDY_CODER_SESSION.to_string(),
            },
        },
        grant: Grant {
            session_id: TDDY_CODER_SESSION.to_string(),
            project_id: TDDY_CODER_PROJECT.to_string(),
            granted_by: support::OPERATOR.to_string(),
            granted_at_unix_ms: 1,
        },
        audit_id: "audit-eval-routing-1".to_string(),
    }
}

fn an_eval(window_id: &str) -> EvalCall {
    EvalCall {
        window_id: window_id.to_string(),
        script: "return document.title;".to_string(),
        session_name: "fix the drawer".to_string(),
    }
}

/// A desktop window attached over the in-process bridge, held open: its id, and the frames the
/// daemon sends it, in order.
async fn a_desktop_window(
    service: &tddy_app_debug::AppDebugServiceImpl,
) -> (
    String,
    impl Stream<Item = Result<AppDebugFrame, Status>> + Unpin,
) {
    let mut stream = service
        .attach_window(Request::with_metadata(
            AttachWindowRequest {
                session_token: OPERATOR_TOKEN.to_string(),
                user_agent: "Tddy Desktop (Tauri)".to_string(),
                page_path: "/".to_string(),
                capabilities: vec!["list".to_string()],
            },
            RequestMetadata::over(RequestTransport::InProcess),
        ))
        .await
        .expect("the desktop webview attaches over its IPC bridge")
        .into_inner();
    let frame = tokio_stream::StreamExt::next(&mut stream)
        .await
        .expect("an attached window is told its availability first")
        .expect("the availability frame arrives");
    let window_id = match frame.frame {
        Some(Frame::Availability(availability)) => availability.window_id,
        other => panic!("the first frame must be Availability, was {other:?}"),
    };
    (window_id, stream)
}

/// The next request frame the window receives.
async fn the_next_request(
    stream: &mut (impl Stream<Item = Result<AppDebugFrame, Status>> + Unpin),
) -> tddy_service_interface::proto::app_debug::WindowRequest {
    let frame = tokio_stream::StreamExt::next(stream)
        .await
        .expect("the window is asked something")
        .expect("the request is delivered");
    match frame.frame {
        Some(Frame::Request(request)) => request,
        other => panic!("the frame must be a request, was {other:?}"),
    }
}

/// The window answers its pending request `request_id` with `answer`, as the page does.
async fn the_window_answers(
    service: &tddy_app_debug::AppDebugServiceImpl,
    window_id: &str,
    request_id: &str,
    answer: Answer,
) {
    service
        .answer_request(Request::direct(AnswerRequestRequest {
            session_token: OPERATOR_TOKEN.to_string(),
            window_id: window_id.to_string(),
            request_id: request_id.to_string(),
            answer: Some(answer),
        }))
        .await
        .expect("the page's answer is accepted");
}

#[tokio::test]
async fn a_desktop_window_runs_its_approved_script_through_the_native_evaluator() {
    // Given a desktop window on a daemon whose host handed over a native evaluator
    let evaluator = RecordedNativeEvals::default();
    let daemon = a_daemon_hosting_tddy_coder()
        .with_native_evaluator(evaluator.clone())
        .start();
    let service = daemon.tools.service();
    let (window_id, mut stream) = a_desktop_window(&service).await;

    // When its eval is run: the operator approves in the window, the host's native evaluation
    // starts the approved script, and the page answers the settled value over the request path
    let tools = std::sync::Arc::clone(&daemon.tools);
    let eval_window_id = window_id.clone();
    let running = tokio::spawn(async move {
        run_eval(&tools, &an_admitted_agent_call(), an_eval(&eval_window_id)).await
    });
    let approval_request = the_next_request(&mut stream).await;
    assert!(
        matches!(approval_request.body, Some(Body::ApproveEval(_))),
        "{}",
        approval_request.request_id
    );
    the_window_answers(
        &service,
        &window_id,
        &approval_request.request_id,
        Answer::EvalApproval(EvalApproval { approved: true }),
    )
    .await;

    // Then the script was started through the native evaluator, under the run's own request id —
    // the one the page's `runApproved` accepts
    let run_request = the_next_request(&mut stream).await;
    assert!(matches!(run_request.body, Some(Body::RunApprovedEval(_))));
    let started = evaluator.wait_for_a_start().await;
    assert_eq!(
        started,
        vec![(
            run_request.request_id.clone(),
            "return document.title;".to_string()
        )]
    );

    // And when the page answers the settled value, that is what the eval returns
    the_window_answers(
        &service,
        &window_id,
        &run_request.request_id,
        Answer::EvalResult(EvalResult {
            outcome: Some(Outcome::ValueJson("\"the title\"".to_string())),
        }),
    )
    .await;
    let settled = running
        .await
        .expect("the eval finishes")
        .expect("the eval is served");
    assert_eq!(settled, Ok("\"the title\"".to_string()));
}

#[tokio::test]
async fn a_desktop_window_without_a_native_evaluator_is_refused_and_never_asked() {
    // Given a desktop window on a daemon whose host handed over no native evaluator
    let daemon = a_daemon_hosting_tddy_coder().start();
    let service = daemon.tools.service();
    let (window_id, mut stream) = a_desktop_window(&service).await;

    // When its eval is run
    let refused = run_eval(
        &daemon.tools,
        &an_admitted_agent_call(),
        an_eval(&window_id),
    )
    .await
    .expect_err("the script cannot run in the page and there is nothing to start it with");

    // Then it is refused before the operator is asked: the window received no request at all
    assert_eq!(
        refused.code,
        RefusalCode::FailedPrecondition,
        "{}",
        refused.reason
    );
    assert!(
        refused.reason.contains("no native evaluator"),
        "{}",
        refused.reason
    );
    let nothing_asked: Result<Option<Result<AppDebugFrame, Status>>, _> = tokio::time::timeout(
        std::time::Duration::from_millis(100),
        tokio_stream::StreamExt::next(&mut stream),
    )
    .await;
    assert!(
        nothing_asked.is_err(),
        "the window was asked something: {nothing_asked:?}"
    );
}
