//! The only path by which the daemon asks an attached window something and waits for its answer
//! (`#app-debug` n2). A [`WindowRequest`] goes out on the window's attach stream; the page answers
//! with `AnswerRequest`, and the pump matches that answer to the waiting call.
//!
//! - **Deadline.** A request the window does not answer in time is refused as timed out, and the
//!   timeout is audited under the call's `audit_id`.
//! - **Bounds.** Each window holds at most [`PumpLimits::max_pending_per_window`] unanswered
//!   requests; one more is refused. Each session may send at most
//!   [`PumpLimits::max_requests_per_session_per_second`].
//! - **Single use.** An answer is accepted once, and only from the window its request went to.
//!
//! Feature doc: docs/ft/coder/1-WIP/PRD-2026-12-06-app-debug-logs.md.

use std::sync::Arc;
use std::time::Duration;

use tddy_service::proto::app_debug::{answer_request_request, AppDebugFrame, WindowRequest};

use crate::audit::AuditLog;
use crate::refusal::Refusal;

/// Where a window's frames go: its attach stream.
pub trait FrameSink: Send + Sync {
    /// Push `frame` onto the window's stream. `false` when the window has gone.
    fn send(&self, frame: AppDebugFrame) -> bool;
}

/// The pump's bounds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PumpLimits {
    /// How long a request waits for its answer.
    pub deadline: Duration,
    pub max_pending_per_window: usize,
    pub max_requests_per_session_per_second: u32,
}

impl Default for PumpLimits {
    /// 10 s, 16 pending per window, 10 requests per session per second.
    fn default() -> Self {
        Self {
            deadline: Duration::from_secs(10),
            max_pending_per_window: 16,
            max_requests_per_session_per_second: 10,
        }
    }
}

/// A window's answer, as the waiting call receives it.
pub type WindowAnswer = answer_request_request::Answer;

/// One request on its way to a window.
#[derive(Debug, Clone, PartialEq)]
pub struct Outgoing {
    /// The admitted call's audit id: a timeout is recorded under it.
    pub audit_id: String,
    pub session_id: String,
    pub window_id: String,
    /// The request's body; the pump mints its `request_id`.
    pub request: WindowRequest,
}

/// The request path of one running daemon.
pub struct RequestPump {
    limits: PumpLimits,
    audit: AuditLog,
}

impl RequestPump {
    #[must_use]
    pub fn new(limits: PumpLimits, audit: AuditLog) -> Self {
        Self { limits, audit }
    }

    #[must_use]
    pub fn limits(&self) -> PumpLimits {
        self.limits
    }

    /// Route `window_id`'s requests to `sink` until [`RequestPump::close`].
    pub fn open(&self, window_id: &str, sink: Arc<dyn FrameSink>) {
        let _ = (&self.audit, window_id, sink);
        // TODO(logs): implement
        unimplemented!("TODO(logs): implement RequestPump::open")
    }

    /// Stop routing to `window_id`; its pending requests fail at once.
    pub fn close(&self, window_id: &str) {
        let _ = window_id;
        // TODO(logs): implement
        unimplemented!("TODO(logs): implement RequestPump::close")
    }

    /// Send `outgoing` and wait for its answer. Refuses `failed_precondition` when the window's queue
    /// is full, the session is over its rate, or the window is not open; refuses with the
    /// `timed_out` reason (audited) when the deadline passes; `not_found` for an unknown window.
    pub async fn send(&self, outgoing: Outgoing) -> Result<WindowAnswer, Refusal> {
        let _ = outgoing;
        // TODO(logs): implement
        unimplemented!("TODO(logs): implement RequestPump::send")
    }

    /// [`RequestPump::send`] with its own deadline instead of [`PumpLimits::deadline`]
    /// (`#app-debug` n3: an eval's approval waits 60 s, its run 10 s).
    pub async fn send_with_deadline(
        &self,
        outgoing: Outgoing,
        deadline: Duration,
    ) -> Result<WindowAnswer, Refusal> {
        let _ = (outgoing, deadline);
        // TODO(eval-browser): implement
        unimplemented!("TODO(eval-browser): implement RequestPump::send_with_deadline")
    }

    /// Deliver a page's answer. Refuses (`permission_denied`) an answer from another window than the
    /// request's, and (`not_found`) an unknown or already-answered request.
    pub fn answer(
        &self,
        window_id: &str,
        request_id: &str,
        answer: WindowAnswer,
    ) -> Result<(), Refusal> {
        let _ = (window_id, request_id, answer);
        // TODO(logs): implement
        unimplemented!("TODO(logs): implement RequestPump::answer")
    }

    /// How many requests `window_id` has not yet answered.
    #[must_use]
    pub fn pending(&self, window_id: &str) -> usize {
        let _ = window_id;
        // TODO(logs): implement
        unimplemented!("TODO(logs): implement RequestPump::pending")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;
    use tddy_service::proto::app_debug::{
        app_debug_frame::Frame, window_request::Body, GetLogLevel,
    };

    use crate::refusal::RefusalCode;

    #[derive(Default)]
    struct Recording(Mutex<Vec<AppDebugFrame>>);

    impl FrameSink for Recording {
        fn send(&self, frame: AppDebugFrame) -> bool {
            self.0.lock().expect("lock").push(frame);
            true
        }
    }

    impl Recording {
        fn requests(&self) -> usize {
            self.0
                .lock()
                .expect("lock")
                .iter()
                .filter(|frame| matches!(frame.frame, Some(Frame::Request(_))))
                .count()
        }
    }

    fn a_pump(limits: PumpLimits) -> (Arc<RequestPump>, tempfile::TempDir) {
        let dir = tempfile::tempdir().expect("audit dir");
        (
            Arc::new(RequestPump::new(
                limits,
                AuditLog::at(dir.path().to_path_buf()),
            )),
            dir,
        )
    }

    fn to(window_id: &str, session_id: &str) -> Outgoing {
        Outgoing {
            audit_id: format!("audit-{window_id}-{session_id}"),
            session_id: session_id.to_string(),
            window_id: window_id.to_string(),
            request: WindowRequest {
                request_id: String::new(),
                body: Some(Body::GetLogLevel(GetLogLevel {})),
            },
        }
    }

    #[tokio::test]
    async fn a_request_to_a_window_that_is_not_open_is_refused_as_not_found() {
        // Given a pump with no window open
        let (pump, _dir) = a_pump(PumpLimits::default());

        // When a request is sent
        let refused = pump
            .send(to("window-gone", "s"))
            .await
            .expect_err("no such window");

        // Then it is refused as not found
        assert_eq!(refused.code, RefusalCode::NotFound);
    }

    #[tokio::test]
    async fn closing_a_window_fails_its_pending_requests_at_once() {
        // Given a request waiting on an open window
        let (pump, _dir) = a_pump(PumpLimits {
            deadline: Duration::from_secs(30),
            ..PumpLimits::default()
        });
        let window = Arc::new(Recording::default());
        pump.open("w", window.clone());
        let waiting = {
            let pump = Arc::clone(&pump);
            tokio::spawn(async move { pump.send(to("w", "s")).await })
        };
        while window.requests() == 0 {
            tokio::task::yield_now().await;
        }

        // When the window closes
        pump.close("w");

        // Then the waiting call fails well before its deadline, and nothing is pending
        let result = tokio::time::timeout(Duration::from_secs(1), waiting)
            .await
            .expect("the call fails at once")
            .expect("the task finishes");
        assert_eq!(
            result.map_err(|refusal| refusal.code),
            Err(RefusalCode::FailedPrecondition)
        );
        assert_eq!(pump.pending("w"), 0);
    }

    #[tokio::test]
    async fn a_session_over_its_rate_is_refused_without_reaching_the_window() {
        // Given a pump allowing one request per session per second, and one already sent
        let (pump, _dir) = a_pump(PumpLimits {
            deadline: Duration::from_secs(30),
            max_pending_per_window: 16,
            max_requests_per_session_per_second: 1,
        });
        let window = Arc::new(Recording::default());
        pump.open("w", window.clone());
        {
            let pump = Arc::clone(&pump);
            tokio::spawn(async move { pump.send(to("w", "s")).await });
        }
        while window.requests() == 0 {
            tokio::task::yield_now().await;
        }

        // When the same session sends again within the second
        let refused = pump.send(to("w", "s")).await.expect_err("over its rate");

        // Then it is refused and the window received only the first
        assert_eq!(refused.code, RefusalCode::FailedPrecondition);
        assert_eq!(window.requests(), 1);
    }

    #[tokio::test]
    async fn every_request_gets_its_own_minted_request_id() {
        // Given an open window
        let (pump, _dir) = a_pump(PumpLimits::default());
        let window = Arc::new(Recording::default());
        pump.open("w", window.clone());

        // When two requests are sent
        for session in ["a", "b"] {
            let pump = Arc::clone(&pump);
            tokio::spawn(async move { pump.send(to("w", session)).await });
        }
        while window.requests() < 2 {
            tokio::task::yield_now().await;
        }

        // Then each carries a distinct, non-empty request id
        let ids: Vec<String> = window
            .0
            .lock()
            .expect("lock")
            .iter()
            .filter_map(|frame| match &frame.frame {
                Some(Frame::Request(request)) => Some(request.request_id.clone()),
                _ => None,
            })
            .collect();
        assert_eq!(ids.len(), 2);
        assert!(ids.iter().all(|id| !id.is_empty()));
        assert_ne!(ids[0], ids[1]);
    }
}
