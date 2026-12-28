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

use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use tddy_service_interface::proto::app_debug::{
    answer_request_request, app_debug_frame, AppDebugFrame, WindowRequest,
};

use crate::audit::{AuditLog, AuditOutcome, AuditRecord};
use crate::refusal::{Refusal, RefusalCode};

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

/// One request a window has not answered yet. Its window lives in [`PumpState::by_request_id`],
/// keyed by request id; the waiting [`RequestPump::send`] carries the ids its outcome is audited
/// under, so the entry needs none of them.
struct PendingRequest {
    request_id: String,
    /// Dropping this fails the waiting [`RequestPump::send`] at once — a window closing fails all
    /// of its pending requests this way.
    answer: tokio::sync::oneshot::Sender<WindowAnswer>,
}

/// A request the pump dispatched to its window, whose answer has not arrived yet
/// (`#app-debug` n5). Awaited with [`RequestPump::await_answer`], under the same deadline,
/// single-use and auditing rules as [`RequestPump::send_with_deadline`].
pub(crate) struct Dispatched {
    /// The request as the window received it, its id minted.
    pub request: WindowRequest,
    answer: tokio::sync::oneshot::Receiver<WindowAnswer>,
    audit_id: String,
    session_id: String,
    window_id: String,
}

/// One open window: where its frames go, and what it has not answered yet.
struct WindowEntry {
    sink: Arc<dyn FrameSink>,
    pending: Vec<PendingRequest>,
}

/// Everything the pump holds, behind one lock: every critical section is short and never awaits.
#[derive(Default)]
struct PumpState {
    windows: HashMap<String, WindowEntry>,
    /// A pending request's id to the window it was sent to — `answer` looks a request up by id from
    /// whichever window answers, and an answer from any other window is refused.
    by_request_id: HashMap<String, String>,
    /// Each session's send instants within the last second.
    rates: HashMap<String, VecDeque<Instant>>,
}

/// The request path of one running daemon.
pub struct RequestPump {
    limits: PumpLimits,
    audit: AuditLog,
    state: Mutex<PumpState>,
}

impl RequestPump {
    #[must_use]
    pub fn new(limits: PumpLimits, audit: AuditLog) -> Self {
        Self {
            limits,
            audit,
            state: Mutex::new(PumpState::default()),
        }
    }

    /// Route `window_id`'s requests to `sink` until [`RequestPump::close`].
    pub fn open(&self, window_id: &str, sink: Arc<dyn FrameSink>) {
        self.lock().windows.insert(
            window_id.to_string(),
            WindowEntry {
                sink,
                pending: Vec::new(),
            },
        );
    }

    /// Stop routing to `window_id`; its pending requests fail at once.
    pub fn close(&self, window_id: &str) {
        let mut state = self.lock();
        if let Some(entry) = state.windows.remove(window_id) {
            for pending in entry.pending {
                // Dropping the oneshot's sender ends the waiting send; the index must forget the
                // request too, so a late answer is refused as unknown rather than misdelivered.
                state.by_request_id.remove(&pending.request_id);
            }
        }
    }

    /// Send `outgoing` and wait for its answer. Refuses `failed_precondition` when the window's queue
    /// is full, the session is over its rate, or the window is not open; refuses with the
    /// `timed_out` reason (audited) when the deadline passes; `not_found` for an unknown window.
    pub async fn send(&self, outgoing: Outgoing) -> Result<WindowAnswer, Refusal> {
        self.send_with_deadline(outgoing, self.limits.deadline)
            .await
            .map(|(_request, answer)| answer)
    }

    /// [`RequestPump::send`] under `deadline` instead of [`PumpLimits::deadline`]
    /// (`#app-debug` n3: an eval's approval waits 60 s, its run 10 s). Every other rule — the
    /// queue, the rate, the single-use answer, the auditing — is the pump's own, unchanged.
    /// Returns the request as the window received it, its id minted: the eval's two phases name
    /// each other's ids, and the desktop's native evaluation starts the approved script under the
    /// run's (`#app-debug` n5).
    pub async fn send_with_deadline(
        &self,
        outgoing: Outgoing,
        deadline: Duration,
    ) -> Result<(WindowRequest, WindowAnswer), Refusal> {
        let dispatched = self.dispatch_outgoing(outgoing)?;
        self.await_answer(dispatched, deadline).await
    }

    /// Dispatch `outgoing`'s request to its window without waiting for the answer
    /// (`#app-debug` n5): the native eval's run phase starts the host's evaluation once the page
    /// has the run, then awaits under the same deadline, single-use and auditing rules as
    /// [`RequestPump::send_with_deadline`] — see [`RequestPump::await_answer`].
    pub(crate) fn dispatch_outgoing(&self, outgoing: Outgoing) -> Result<Dispatched, Refusal> {
        let Outgoing {
            audit_id,
            session_id,
            window_id,
            mut request,
        } = outgoing;
        let (sink, answer) = self.dispatch(&audit_id, &session_id, &window_id, &mut request)?;
        let frame = AppDebugFrame {
            frame: Some(app_debug_frame::Frame::Request(request.clone())),
        };
        if !sink.send(frame) {
            // The window's stream has gone: everything it held pending fails at once, this request
            // included.
            self.close(&window_id);
            let refusal = Refusal::new(
                RefusalCode::FailedPrecondition,
                format!("the stream to window {window_id} ended before the request could be sent"),
            );
            self.audit_outcome(
                &audit_id,
                &session_id,
                &window_id,
                AuditOutcome::Refused,
                &refusal.reason,
            );
            return Err(refusal);
        }
        Ok(Dispatched {
            request,
            answer,
            audit_id,
            session_id,
            window_id,
        })
    }

    /// Wait for [`RequestPump::dispatch_outgoing`]'s request to be answered, under `deadline`,
    /// returning the request as the window received it alongside the answer. A window that closed
    /// fails its waiting request at once, and a deadline that passes forgets the pending request,
    /// both audited under the call's audit id — the same rules [`RequestPump::send_with_deadline`]
    /// applies.
    pub(crate) async fn await_answer(
        &self,
        dispatched: Dispatched,
        deadline: Duration,
    ) -> Result<(WindowRequest, WindowAnswer), Refusal> {
        let Dispatched {
            request,
            answer,
            audit_id,
            session_id,
            window_id,
        } = dispatched;
        let request_id = request.request_id.clone();
        match tokio::time::timeout(deadline, answer).await {
            Ok(Ok(answer)) => Ok((request, answer)),
            // The oneshot's sender is gone: the window closed and its pending requests failed.
            Ok(Err(_closed)) => {
                let refusal = Refusal::new(
                    RefusalCode::FailedPrecondition,
                    format!("window {window_id} closed before answering request {request_id}"),
                );
                self.audit_outcome(
                    &audit_id,
                    &session_id,
                    &window_id,
                    AuditOutcome::Refused,
                    &refusal.reason,
                );
                Err(refusal)
            }
            Err(_elapsed) => {
                self.take_pending(&request_id);
                let refusal = Refusal::new(
                    RefusalCode::Unavailable,
                    format!(
                        "window {window_id} did not answer request {request_id} within {deadline:?} \
                         — timed out"
                    ),
                );
                self.audit_outcome(
                    &audit_id,
                    &session_id,
                    &window_id,
                    AuditOutcome::TimedOut,
                    &refusal.reason,
                );
                Err(refusal)
            }
        }
    }

    /// Register `request` on its window and return the sink to push it through with the oneshot the
    /// answer arrives on. Every refusal here is audited under the call's `audit_id`.
    fn dispatch(
        &self,
        audit_id: &str,
        session_id: &str,
        window_id: &str,
        request: &mut WindowRequest,
    ) -> Result<
        (
            Arc<dyn FrameSink>,
            tokio::sync::oneshot::Receiver<WindowAnswer>,
        ),
        Refusal,
    > {
        let mut state = self.lock();
        // Splitting the state's fields apart needs one dereference of the guard, not one per field.
        let state = &mut *state;
        let Some(entry) = state.windows.get_mut(window_id) else {
            let refusal = Refusal::new(
                RefusalCode::NotFound,
                format!("no window {window_id} is attached, so nothing answers its requests"),
            );
            self.audit_outcome(
                audit_id,
                session_id,
                window_id,
                AuditOutcome::Refused,
                &refusal.reason,
            );
            return Err(refusal);
        };
        if !self.admit_rate(&mut state.rates, session_id) {
            let refusal = Refusal::new(
                RefusalCode::FailedPrecondition,
                format!(
                    "session {session_id} is over its rate of {} requests per second",
                    self.limits.max_requests_per_session_per_second
                ),
            );
            self.audit_outcome(
                audit_id,
                session_id,
                window_id,
                AuditOutcome::Refused,
                &refusal.reason,
            );
            return Err(refusal);
        }
        if entry.pending.len() >= self.limits.max_pending_per_window {
            let refusal = Refusal::new(
                RefusalCode::FailedPrecondition,
                format!(
                    "window {window_id} already holds {} unanswered requests",
                    entry.pending.len()
                ),
            );
            self.audit_outcome(
                audit_id,
                session_id,
                window_id,
                AuditOutcome::Refused,
                &refusal.reason,
            );
            return Err(refusal);
        }
        let request_id = mint_request_id();
        request.request_id = request_id.clone();
        let (answer, waiting) = tokio::sync::oneshot::channel();
        entry.pending.push(PendingRequest {
            request_id: request_id.clone(),
            answer,
        });
        state
            .by_request_id
            .insert(request_id, window_id.to_string());
        Ok((Arc::clone(&entry.sink), waiting))
    }

    /// Whether `session_id` may send another request this second; records the send when it may.
    /// A session over its rate is refused before anything reaches its window.
    fn admit_rate(&self, rates: &mut HashMap<String, VecDeque<Instant>>, session_id: &str) -> bool {
        let now = Instant::now();
        let sent = rates.entry(session_id.to_string()).or_default();
        while sent
            .front()
            .is_some_and(|at| now.duration_since(*at) >= Duration::from_secs(1))
        {
            sent.pop_front();
        }
        if sent.len() as u32 >= self.limits.max_requests_per_session_per_second {
            return false;
        }
        sent.push_back(now);
        true
    }

    /// Forget a pending request, when it is still there — a timed-out request cannot be answered
    /// afterwards.
    fn take_pending(&self, request_id: &str) {
        let mut state = self.lock();
        let Some(window_id) = state.by_request_id.remove(request_id) else {
            return;
        };
        if let Some(entry) = state.windows.get_mut(&window_id) {
            if let Some(at) = entry
                .pending
                .iter()
                .position(|p| p.request_id == request_id)
            {
                entry.pending.remove(at);
            }
        }
    }

    /// Deliver a page's answer. Refuses (`permission_denied`) an answer from another window than the
    /// request's, and (`not_found`) an unknown or already-answered request.
    pub fn answer(
        &self,
        window_id: &str,
        request_id: &str,
        answer: WindowAnswer,
    ) -> Result<(), Refusal> {
        let mut state = self.lock();
        let state = &mut *state;
        let Some(sent_to) = state.by_request_id.get(request_id).cloned() else {
            return Err(Refusal::new(
                RefusalCode::NotFound,
                format!("no pending request {request_id} to answer"),
            ));
        };
        if sent_to != window_id {
            return Err(Refusal::new(
                RefusalCode::PermissionDenied,
                format!("request {request_id} was sent to window {sent_to}, not to {window_id}"),
            ));
        }
        let Some(entry) = state.windows.get_mut(window_id) else {
            // The window closed between the two lookups; its pending requests are already failed.
            state.by_request_id.remove(request_id);
            return Err(Refusal::new(
                RefusalCode::NotFound,
                format!("window {window_id} is no longer attached"),
            ));
        };
        let Some(at) = entry
            .pending
            .iter()
            .position(|pending| pending.request_id == request_id)
        else {
            state.by_request_id.remove(request_id);
            return Err(Refusal::new(
                RefusalCode::NotFound,
                format!("no pending request {request_id} to answer"),
            ));
        };
        let pending = entry.pending.remove(at);
        state.by_request_id.remove(request_id);
        if pending.answer.send(answer).is_err() {
            // The waiting call is gone (it timed out and left); the answer has nowhere to go.
            return Err(Refusal::new(
                RefusalCode::NotFound,
                format!("request {request_id} is no longer being waited on"),
            ));
        }
        Ok(())
    }

    /// How many requests `window_id` has not yet answered.
    #[must_use]
    pub fn pending(&self, window_id: &str) -> usize {
        self.lock()
            .windows
            .get(window_id)
            .map_or(0, |entry| entry.pending.len())
    }

    /// Write `outcome` for a request-path refusal the pump produced itself, so every outcome is
    /// audited exactly once and the caller of [`RequestPump::send`] writes no second record. A
    /// trail that cannot record it is reported, but the refusal itself stands.
    fn audit_outcome(
        &self,
        audit_id: &str,
        session_id: &str,
        window_id: &str,
        outcome: AuditOutcome,
        reason: &str,
    ) {
        let mut record = AuditRecord::base(audit_id.to_string(), outcome, "", "");
        record.session_id = session_id.to_string();
        record.window_id = window_id.to_string();
        record.reason = reason.to_string();
        if let Err(e) = self.audit.append(&record) {
            log::error!(
                "the app debug audit trail could not record the request outcome ({}); the refusal \
                 returned to the caller is: {reason}",
                e.reason
            );
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, PumpState> {
        self.state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

/// A fresh request id: the wall-clock time plus a process-wide counter, so ids are unique within a
/// daemon run and roughly ordered (the same shape [`crate::audit::mint_audit_id`] gives audit ids).
#[must_use]
fn mint_request_id() -> String {
    use std::sync::atomic::{AtomicU64, Ordering};
    static NEXT: AtomicU64 = AtomicU64::new(1);
    format!(
        "req-{}-{:04}",
        std::time::SystemTime::now()
            .duration_since(std::time::SystemTime::UNIX_EPOCH)
            .map(|d| d.as_millis())
            .unwrap_or_default(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;
    use tddy_service_interface::proto::app_debug::{
        app_debug_frame::Frame, window_request::Body, GetLogLevel, LogLevel,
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

    fn a_pump(limits: PumpLimits) -> (Arc<RequestPump>, AuditLog, tempfile::TempDir) {
        let dir = tempfile::tempdir().expect("audit dir");
        let audit = AuditLog::at(dir.path().to_path_buf());
        (
            Arc::new(RequestPump::new(limits, audit.clone())),
            audit,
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
        let (pump, audit, _dir) = a_pump(PumpLimits::default());

        // When a request is sent
        let refused = pump
            .send(to("window-gone", "s"))
            .await
            .expect_err("no such window");

        // Then it is refused as not found, and the refusal is audited under the call's audit id
        assert_eq!(refused.code, RefusalCode::NotFound);
        let audited = audit
            .latest(1)
            .expect("the audit trail is readable")
            .remove(0);
        assert_eq!(
            (audited.audit_id.as_str(), audited.phase),
            ("audit-window-gone-s", AuditOutcome::Refused)
        );
    }

    #[tokio::test]
    async fn closing_a_window_fails_its_pending_requests_at_once() {
        // Given a request waiting on an open window
        let (pump, _audit, _dir) = a_pump(PumpLimits {
            deadline: Duration::from_secs(30),
            ..PumpLimits::default()
        });
        let window = Arc::new(Recording::default());
        pump.open("w", window.clone());
        let waiting = {
            let pump = Arc::clone(&pump);
            tokio::spawn(async move { pump.send(to("w", "s")).await })
        };
        tokio::time::timeout(Duration::from_secs(1), async {
            while window.requests() == 0 {
                tokio::task::yield_now().await;
            }
        })
        .await
        .expect("the request never reached the window");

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
        let (pump, audit, _dir) = a_pump(PumpLimits {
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
        tokio::time::timeout(Duration::from_secs(1), async {
            while window.requests() == 0 {
                tokio::task::yield_now().await;
            }
        })
        .await
        .expect("the request never reached the window");

        // When the same session sends again within the second
        let refused = pump.send(to("w", "s")).await.expect_err("over its rate");

        // Then it is refused and the window received only the first
        assert_eq!(refused.code, RefusalCode::FailedPrecondition);
        assert_eq!(window.requests(), 1);
        let audited = audit
            .latest(1)
            .expect("the audit trail is readable")
            .remove(0);
        assert_eq!(
            (audited.audit_id.as_str(), audited.phase),
            ("audit-w-s", AuditOutcome::Refused)
        );
    }

    #[tokio::test]
    async fn every_request_gets_its_own_minted_request_id() {
        // Given an open window
        let (pump, _audit, _dir) = a_pump(PumpLimits::default());
        let window = Arc::new(Recording::default());
        pump.open("w", window.clone());

        // When two requests are sent
        for session in ["a", "b"] {
            let pump = Arc::clone(&pump);
            tokio::spawn(async move { pump.send(to("w", session)).await });
        }
        tokio::time::timeout(Duration::from_secs(1), async {
            while window.requests() < 2 {
                tokio::task::yield_now().await;
            }
        })
        .await
        .expect("the request never reached the window");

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

    #[tokio::test]
    async fn send_returns_the_request_the_window_received_with_its_minted_id() {
        // Given an open window and a request waiting on it
        let (pump, _audit, _dir) = a_pump(PumpLimits::default());
        let window = Arc::new(Recording::default());
        pump.open("w", window.clone());
        let waiting = {
            let pump = Arc::clone(&pump);
            tokio::spawn(async move {
                pump.send_with_deadline(to("w", "s"), Duration::from_secs(30))
                    .await
            })
        };
        tokio::time::timeout(Duration::from_secs(1), async {
            while window.requests() == 0 {
                tokio::task::yield_now().await;
            }
        })
        .await
        .expect("the request never reached the window");
        let sent_id = window
            .0
            .lock()
            .expect("lock")
            .iter()
            .filter_map(|frame| match &frame.frame {
                Some(Frame::Request(request)) => Some(request.request_id.clone()),
                _ => None,
            })
            .next()
            .expect("the window received the request");

        // When its window answers it
        pump.answer("w", &sent_id, a_log_level_answer())
            .expect("the answer is accepted");

        // Then the send returns that very request, its id minted, alongside the answer — the eval
        // names the ids of its two phases, and the desktop's native evaluation starts the
        // approved script under the run's
        let (request, _answer) = waiting
            .await
            .expect("the waiting call finishes")
            .expect("the waiting call is answered");
        assert_eq!(request.request_id, sent_id);
    }

    fn a_log_level_answer() -> WindowAnswer {
        WindowAnswer::LogLevel(LogLevel {
            mask: "tddy:*".to_string(),
            namespaces_seen: Vec::new(),
        })
    }
}
