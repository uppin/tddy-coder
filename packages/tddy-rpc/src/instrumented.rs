//! An [`RpcService`] that records every call it dispatches via [`RpcCallRecorder`].
//!
//! The wrapper owns no dispatch: [`MultiRpcService`] (or any inner service) answers, and this
//! layer times the call and records it as [`RpcCall`] — `ok` when the inner service answered, the
//! lowercase status code (`not_found`, `internal`, …) when it refused. Durations cover dispatch
//! only: a server stream is recorded when it is established, not when its last message leaves.

use std::sync::Arc;
use std::time::{Duration, Instant};

use async_trait::async_trait;

use crate::bridge::{BidiStreamOutput, RpcResult, RpcService};
use crate::message::{RequestMetadata, RpcMessage};
use crate::status::Status;

/// The serving paths an RPC can arrive on, as the `listener` label names them.
pub mod listeners {
    /// The daemon's public web listener (`/rpc`).
    pub const WEB: &str = "web";
    /// Tddy Desktop's in-process service.
    pub const DESKTOP: &str = "desktop";
    /// The common room's LiveKit RPC participant.
    pub const LIVEKIT_ROSTER: &str = "livekit";
    /// The daemon's local Unix socket.
    pub const LOCAL_SOCKET: &str = "local";
    /// A session's agent-tool socket.
    pub const AGENT_SOCKET: &str = "agent";
}

/// One RPC call, for `tddy_rpc_requests_total` and `tddy_rpc_request_duration_seconds`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RpcCall<'a> {
    pub service: &'a str,
    pub method: &'a str,
    /// The serving path it arrived on ([`listeners`]).
    pub listener: &'a str,
    /// The Connect / gRPC status code name, e.g. `ok`, `not_found`.
    pub code: &'a str,
}

/// Recording port for finished RPC calls emitted by [`InstrumentedRpcService`].
pub trait RpcCallRecorder: Send + Sync {
    fn rpc_completed(&self, call: &RpcCall<'_>, elapsed: Duration);
}

/// [`RpcService`] dispatch with per-call recording through an [`RpcCallRecorder`].
pub struct InstrumentedRpcService<S> {
    inner: S,
    recorder: Arc<dyn RpcCallRecorder>,
    listener: &'static str,
}

impl<S> InstrumentedRpcService<S> {
    /// Dispatch to `inner`, recording every call on `recorder` under `listener` ([`listeners`]).
    pub fn new(inner: S, recorder: Arc<dyn RpcCallRecorder>, listener: &'static str) -> Self {
        Self {
            inner,
            recorder,
            listener,
        }
    }

    /// The wrapped service, for the layers (reflection, tests) that name it directly.
    pub fn inner(&self) -> &S {
        &self.inner
    }

    fn record(&self, service: &str, method: &str, code: &str, started: Instant) {
        self.recorder.rpc_completed(
            &RpcCall {
                service,
                method,
                listener: self.listener,
                code,
            },
            started.elapsed(),
        );
    }
}

/// The [`Status`] of a finished call as the `code` label: `ok`, or the lowercase status name.
fn code_of(result: &RpcResult) -> String {
    match result {
        RpcResult::Unary(Ok(_)) | RpcResult::ServerStream(Ok(_)) => "ok".to_string(),
        RpcResult::Unary(Err(status)) | RpcResult::ServerStream(Err(status)) => {
            status.code().as_str().to_lowercase()
        }
    }
}

#[async_trait]
impl<S: RpcService> RpcService for InstrumentedRpcService<S> {
    fn is_bidi_stream(&self, service: &str, method: &str) -> bool {
        self.inner.is_bidi_stream(service, method)
    }

    async fn handle_rpc(&self, service: &str, method: &str, message: &RpcMessage) -> RpcResult {
        let started = Instant::now();
        let result = self.inner.handle_rpc(service, method, message).await;
        let code = code_of(&result);
        self.record(service, method, &code, started);
        result
    }

    async fn handle_rpc_stream(
        &self,
        service: &str,
        method: &str,
        messages: &[RpcMessage],
    ) -> RpcResult {
        let started = Instant::now();
        let result = self
            .inner
            .handle_rpc_stream(service, method, messages)
            .await;
        let code = code_of(&result);
        self.record(service, method, &code, started);
        result
    }

    async fn start_bidi_stream(
        &self,
        service: &str,
        method: &str,
        metadata: RequestMetadata,
        input_rx: tokio::sync::mpsc::Receiver<RpcMessage>,
    ) -> Result<BidiStreamOutput, Status> {
        let started = Instant::now();
        let result = self
            .inner
            .start_bidi_stream(service, method, metadata, input_rx)
            .await;
        let code = match &result {
            Ok(_) => "ok".to_string(),
            Err(status) => status.code().as_str().to_lowercase(),
        };
        self.record(service, method, &code, started);
        result
    }
}

#[cfg(test)]
mod instrumented_rpc_service_acceptance {
    use super::*;
    use crate::bridge::{MultiRpcService, ServiceEntry};
    use crate::message::{RequestMetadata, RequestTransport};

    fn a_message() -> RpcMessage {
        RpcMessage::new(vec![], RequestMetadata::over(RequestTransport::Direct))
    }

    struct OkService;

    #[async_trait::async_trait]
    impl RpcService for OkService {
        async fn handle_rpc(
            &self,
            _service: &str,
            _method: &str,
            _message: &RpcMessage,
        ) -> RpcResult {
            RpcResult::Unary(Ok(vec![1, 2, 3]))
        }
    }

    type RecordedCall = (String, String, String, String, Duration);

    #[derive(Default)]
    struct RecordingSpy {
        calls: std::sync::Mutex<Vec<RecordedCall>>,
    }

    impl RecordingSpy {
        fn recorded(&self) -> Vec<RecordedCall> {
            self.calls.lock().expect("spy calls lock").clone()
        }
    }

    impl RpcCallRecorder for RecordingSpy {
        fn rpc_completed(&self, call: &RpcCall<'_>, elapsed: Duration) {
            self.calls.lock().expect("spy calls lock").push((
                call.service.to_string(),
                call.method.to_string(),
                call.listener.to_string(),
                call.code.to_string(),
                elapsed,
            ));
        }
    }

    fn wrapped() -> (InstrumentedRpcService<MultiRpcService>, Arc<RecordingSpy>) {
        let spy = Arc::new(RecordingSpy::default());
        let recorder: Arc<dyn RpcCallRecorder> = spy.clone();
        let multi = MultiRpcService::new(vec![ServiceEntry {
            name: "session.SessionService",
            service: Arc::new(OkService),
        }]);
        let svc = InstrumentedRpcService::new(multi, recorder, listeners::WEB);
        (svc, spy)
    }

    #[tokio::test]
    async fn an_answered_call_counts_its_service_method_and_ok() {
        // Given an instrumented roster serving one method
        let (svc, spy) = wrapped();

        // When the call is answered
        let result = svc
            .handle_rpc("session.SessionService", "ListSessions", &a_message())
            .await;

        // Then the answer passes through and the call is recorded as ok
        assert!(matches!(result, RpcResult::Unary(Ok(_))));
        let calls = spy.recorded();
        assert_eq!(calls.len(), 1, "{calls:?}");
        let (service, method, listener, code, _elapsed) = &calls[0];
        assert_eq!(service, "session.SessionService");
        assert_eq!(method, "ListSessions");
        assert_eq!(listener, listeners::WEB);
        assert_eq!(code, "ok");
    }

    #[tokio::test]
    async fn a_refused_call_counts_its_status_code() {
        // Given an instrumented roster with no such service
        let (svc, spy) = wrapped();

        // When the call is refused
        let result = svc
            .handle_rpc("no.SuchService", "Missing", &a_message())
            .await;

        // Then the refusal passes through and the call is recorded as not_found
        assert!(matches!(result, RpcResult::Unary(Err(_))));
        let calls = spy.recorded();
        assert_eq!(calls.len(), 1, "{calls:?}");
        let (service, method, listener, code, _elapsed) = &calls[0];
        assert_eq!(service, "no.SuchService");
        assert_eq!(method, "Missing");
        assert_eq!(listener, listeners::WEB);
        assert_eq!(code, "not_found");
    }
}
