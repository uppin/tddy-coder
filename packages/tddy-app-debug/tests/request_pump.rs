//! Acceptance tests: the daemon→page request path (`#app-debug` n2, PRD
//! PRD-2026-12-06-app-debug-logs.md § Proposed Changes — Answers; threats T10, T11).
//!
//! The pump is driven directly with a recording [`FrameSink`] standing in for a window's attach
//! stream, so these tests exercise n2's own request path and nothing of n1's gate.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use tddy_app_debug::api::audit_outcome::AuditOutcome;
use tddy_app_debug::api::refusal::RefusalCode;
use tddy_app_debug::api::window::{Outgoing, WindowAnswer};
use tddy_app_debug::{AuditLog, FrameSink, PumpLimits, RequestPump};
use tddy_service_interface::proto::app_debug::{
    app_debug_frame::Frame, window_request::Body, AppDebugFrame, GetLogLevel, LogLevel,
    WindowRequest,
};

const WINDOW: &str = "window-1";
const OTHER_WINDOW: &str = "window-2";
const SESSION: &str = "session-on-tddy-coder";

/// A window's attach stream that records every frame pushed onto it.
#[derive(Default)]
struct RecordingWindow {
    frames: Mutex<Vec<AppDebugFrame>>,
}

impl RecordingWindow {
    /// The request ids of the `WindowRequest` frames this window received, in order.
    fn request_ids(&self) -> Vec<String> {
        self.frames
            .lock()
            .expect("frames lock")
            .iter()
            .filter_map(|frame| match &frame.frame {
                Some(Frame::Request(request)) => Some(request.request_id.clone()),
                _ => None,
            })
            .collect()
    }
}

impl FrameSink for RecordingWindow {
    fn send(&self, frame: AppDebugFrame) -> bool {
        self.frames.lock().expect("frames lock").push(frame);
        true
    }
}

fn a_get_log_level(audit_id: &str, window_id: &str) -> Outgoing {
    Outgoing {
        audit_id: audit_id.to_string(),
        session_id: SESSION.to_string(),
        window_id: window_id.to_string(),
        request: WindowRequest {
            request_id: String::new(),
            body: Some(Body::GetLogLevel(GetLogLevel {})),
        },
    }
}

fn a_log_level_answer() -> WindowAnswer {
    WindowAnswer::LogLevel(LogLevel {
        mask: "tddy:rpc:*".to_string(),
        namespaces_seen: vec!["tddy:rpc:livekit-transport".to_string()],
    })
}

/// A pump with `limits`, auditing into a fresh directory, and one recording window opened on it.
fn a_pump_with_one_window(
    limits: PumpLimits,
) -> (
    Arc<RequestPump>,
    Arc<RecordingWindow>,
    AuditLog,
    tempfile::TempDir,
) {
    let dir = tempfile::tempdir().expect("an audit dir");
    let audit = AuditLog::at(dir.path().to_path_buf());
    let pump = Arc::new(RequestPump::new(limits, audit.clone()));
    let window = Arc::new(RecordingWindow::default());
    pump.open(WINDOW, window.clone());
    (pump, window, audit, dir)
}

#[tokio::test]
async fn an_unanswered_request_times_out_after_its_deadline_and_is_audited_timed_out() {
    // Given a pump whose requests wait 50 ms, and a window that never answers
    let (pump, window, audit, _dir) = a_pump_with_one_window(PumpLimits {
        deadline: Duration::from_millis(50),
        ..PumpLimits::default()
    });

    // When a request is sent to it
    let refused = pump
        .send(a_get_log_level("audit-1", WINDOW))
        .await
        .expect_err("an unanswered request must not wait forever");

    // Then the window received it, the call is refused as timed out, and the timeout is audited
    // under the call's audit id
    assert_eq!(window.request_ids().len(), 1);
    assert_eq!(refused.code, RefusalCode::Unavailable, "{}", refused.reason);
    assert!(refused.reason.contains("timed out"), "{}", refused.reason);
    let audited = audit
        .latest(1)
        .expect("the audit trail is readable")
        .remove(0);
    assert_eq!(
        (audited.audit_id.as_str(), audited.phase),
        ("audit-1", AuditOutcome::TimedOut)
    );
    assert_eq!(pump.pending(WINDOW), 0);
}

#[tokio::test]
async fn a_window_queue_beyond_its_bound_refuses_new_requests() {
    // Given a window that may hold two unanswered requests, and already holds two
    let (pump, window, audit, _dir) = a_pump_with_one_window(PumpLimits {
        deadline: Duration::from_secs(30),
        max_pending_per_window: 2,
        max_requests_per_session_per_second: 100,
    });
    for audit_id in ["audit-1", "audit-2"] {
        let pump = Arc::clone(&pump);
        tokio::spawn(async move { pump.send(a_get_log_level(audit_id, WINDOW)).await });
    }
    tokio::time::timeout(Duration::from_secs(1), async {
        while window.request_ids().len() < 2 {
            tokio::task::yield_now().await;
        }
    })
    .await
    .expect("the request never reached the window");

    // When a third is sent
    let refused = pump
        .send(a_get_log_level("audit-3", WINDOW))
        .await
        .expect_err("a full window queue must refuse");

    // Then it is refused without reaching the window, and the refusal is audited under the
    // call's audit id
    assert_eq!(
        refused.code,
        RefusalCode::FailedPrecondition,
        "{}",
        refused.reason
    );
    assert_eq!(window.request_ids().len(), 2);
    assert_eq!(pump.pending(WINDOW), 2);
    let audited = audit
        .latest(1)
        .expect("the audit trail is readable")
        .remove(0);
    assert_eq!(
        (audited.audit_id.as_str(), audited.phase),
        ("audit-3", AuditOutcome::Refused)
    );
}

#[tokio::test]
async fn an_answer_is_accepted_once_and_only_from_the_window_it_was_sent_to() {
    // Given a request waiting on the window
    let (pump, window, _audit, _dir) = a_pump_with_one_window(PumpLimits::default());
    let waiting = {
        let pump = Arc::clone(&pump);
        tokio::spawn(async move { pump.send(a_get_log_level("audit-1", WINDOW)).await })
    };
    tokio::time::timeout(Duration::from_secs(1), async {
        while window.request_ids().is_empty() {
            tokio::task::yield_now().await;
        }
    })
    .await
    .expect("the request never reached the window");
    let request_id = window.request_ids().remove(0);

    // When another window answers it, then its own window answers twice
    let from_another_window = pump.answer(OTHER_WINDOW, &request_id, a_log_level_answer());
    let first = pump.answer(WINDOW, &request_id, a_log_level_answer());
    let second = pump.answer(WINDOW, &request_id, a_log_level_answer());

    // Then only the first answer from its own window is delivered
    assert_eq!(
        from_another_window.map_err(|refusal| refusal.code),
        Err(RefusalCode::PermissionDenied)
    );
    assert_eq!(first, Ok(()));
    assert_eq!(
        second.map_err(|refusal| refusal.code),
        Err(RefusalCode::NotFound)
    );
    assert_eq!(
        waiting
            .await
            .expect("the waiting call finishes")
            .expect("the waiting call is answered"),
        a_log_level_answer()
    );
}
