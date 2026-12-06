//! Counting the tonic gRPC calls the local Unix socket serves, on the daemon's metrics.
//!
//! The socket's listener is a raw tonic `Server` over the generated `*ServiceServer`s — not a
//! `tddy_rpc::RpcService` roster — so it cannot wear [`tddy_rpc::InstrumentedRpcService`]. This
//! layer gives it the same recording instead: every call is timed and recorded as a
//! [`tddy_metrics::RpcCall`] under `listeners::LOCAL_SOCKET` by the same
//! [`tddy_metrics::DaemonMetrics::rpc_completed`] the instrumented engine uses, so the transports
//! answer the one family rather than growing a second set of it.
//!
//! The `code` label is the gRPC status the call ended with — from the response headers for a
//! trailers-only refusal, otherwise from the trailers, read when the body ends. Two ends carry no
//! status, and both are recorded explicitly, never as success: a stream that ends without trailers
//! (the transport died under the call) as `unknown`, and a body dropped before any status arrived
//! (the caller walked away from the call) as `cancelled`.

use std::pin::Pin;
use std::sync::Arc;
use std::task::{Context, Poll};
use std::time::Instant;

use http::Request;
use http_body::Body;
use tddy_metrics::RpcCall;
use tonic::body::BoxBody;
use tower::{Layer, Service};

/// The `code` recorded for a call whose transport ended without reporting a gRPC status — the
/// gRPC spec maps an unreportable state to Unknown, and success is never assumed.
const NO_STATUS_REPORTED: &str = "unknown";
/// The `code` recorded when a response body is dropped before a status arrived: the caller
/// walked away from the call.
const DROPPED_BEFORE_STATUS: &str = "cancelled";

/// Layer the generated gRPC servers with call counting on `metrics`.
#[derive(Clone)]
pub struct CountGrpcCalls {
    metrics: Arc<tddy_metrics::DaemonMetrics>,
}

impl CountGrpcCalls {
    pub fn new(metrics: Arc<tddy_metrics::DaemonMetrics>) -> Self {
        Self { metrics }
    }
}

impl<S> Layer<S> for CountGrpcCalls {
    type Service = CountGrpcService<S>;

    fn layer(&self, inner: S) -> Self::Service {
        CountGrpcService {
            inner,
            metrics: Arc::clone(&self.metrics),
        }
    }
}

/// One layer of call counting: what the wrapped stack answers, counted once on the way through.
#[derive(Clone)]
pub struct CountGrpcService<S> {
    inner: S,
    metrics: Arc<tddy_metrics::DaemonMetrics>,
}

impl<S> Service<Request<BoxBody>> for CountGrpcService<S>
where
    S: Service<Request<BoxBody>, Response = http::Response<BoxBody>> + Send + 'static,
    S::Error: Send + 'static,
    S::Future: Send + 'static,
{
    type Response = http::Response<BoxBody>;
    type Error = S::Error;
    type Future =
        Pin<Box<dyn std::future::Future<Output = Result<Self::Response, S::Error>> + Send>>;

    fn poll_ready(&mut self, cx: &mut Context<'_>) -> Poll<Result<(), Self::Error>> {
        self.inner.poll_ready(cx)
    }

    fn call(&mut self, request: Request<BoxBody>) -> Self::Future {
        let metrics = Arc::clone(&self.metrics);
        let path = request.uri().path().to_string();
        let started = Instant::now();
        let inner = self.inner.call(request);
        Box::pin(async move {
            let response = match inner.await {
                Ok(response) => response,
                // An error the wrapped stack raised before answering — no call happened.
                Err(error) => return Err(error),
            };
            // A trailers-only response — a refusal before any message was produced — reports its
            // status in the headers, and the body that follows carries no more news.
            match grpc_status_from(response.headers()) {
                Some(code) => {
                    record_call(&metrics, &path, code, started);
                    Ok(response)
                }
                None => {
                    let (parts, body) = response.into_parts();
                    let counted = CountedBody::start(body, metrics, path, started);
                    Ok(http::Response::from_parts(parts, BoxBody::new(counted)))
                }
            }
        })
    }
}

/// A response body that records its call exactly once, when the status becomes known.
struct CountedBody {
    inner: BoxBody,
    state: CountState,
}

enum CountState {
    Counting {
        metrics: Arc<tddy_metrics::DaemonMetrics>,
        path: String,
        started: Instant,
    },
    Counted,
}

impl CountedBody {
    fn start(
        inner: BoxBody,
        metrics: Arc<tddy_metrics::DaemonMetrics>,
        path: String,
        started: Instant,
    ) -> Self {
        Self {
            inner,
            state: CountState::Counting {
                metrics,
                path,
                started,
            },
        }
    }

    /// Record the call once; the state machine keeps a second record impossible.
    fn record(&mut self, code: &str) {
        if let CountState::Counting {
            metrics,
            path,
            started,
        } = &self.state
        {
            record_call(metrics, path, code, *started);
        }
        self.state = CountState::Counted;
    }
}

impl Drop for CountedBody {
    fn drop(&mut self) {
        if matches!(self.state, CountState::Counting { .. }) {
            self.record(DROPPED_BEFORE_STATUS);
        }
    }
}

// `BoxBody` is `Unpin`, so the projection is a plain dereference.
impl Body for CountedBody {
    type Data = bytes::Bytes;
    type Error = tonic::Status;

    fn poll_frame(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
    ) -> Poll<Option<Result<http_body::Frame<Self::Data>, Self::Error>>> {
        let this = self.get_mut();
        match Pin::new(&mut this.inner).poll_frame(cx) {
            Poll::Ready(Some(Ok(frame))) => {
                if let Some(trailers) = frame.trailers_ref() {
                    let code = grpc_status_from(trailers)
                        .unwrap_or(NO_STATUS_REPORTED)
                        .to_string();
                    this.record(&code);
                }
                Poll::Ready(Some(Ok(frame)))
            }
            Poll::Ready(None) => {
                // End of stream with no trailers: no status was ever reported.
                this.record(NO_STATUS_REPORTED);
                Poll::Ready(None)
            }
            Poll::Ready(Some(Err(status))) => {
                this.record(tonic_code_name(status.code()));
                Poll::Ready(Some(Err(status)))
            }
            Poll::Pending => Poll::Pending,
        }
    }
}

/// Record one finished gRPC call the way the instrumented engine records its calls: the same
/// families, the same labels, the one `local` listener.
fn record_call(metrics: &tddy_metrics::DaemonMetrics, path: &str, code: &str, started: Instant) {
    match split_grpc_path(path) {
        Some((service, method)) => metrics.rpc_completed(
            &RpcCall {
                service,
                method,
                listener: tddy_metrics::listeners::LOCAL_SOCKET,
                code,
            },
            started.elapsed(),
        ),
        // A request whose path is not a gRPC method is not an RPC call to count; say so rather
        // than record it under a made-up name.
        None => log::warn!(
            target: "tddy_daemon::metrics_grpc",
            "a local-socket request at {path:?} is not a gRPC method path; it is not counted"
        ),
    }
}

/// The `(service, method)` of a gRPC path (`/pkg.Service/Method`), or `None` for a path that is
/// not one.
fn split_grpc_path(path: &str) -> Option<(&str, &str)> {
    let path = path.strip_prefix('/')?;
    let (service, method) = path.split_once('/')?;
    if service.is_empty() || method.is_empty() || method.contains('/') {
        return None;
    }
    Some((service, method))
}

/// The gRPC code name a `grpc-status` header or trailer carries, or `None` when it is absent.
/// A value that is not a gRPC code number reads as `unknown`, the spec's own answer to a status
/// it cannot interpret.
fn grpc_status_from(headers: &http::HeaderMap) -> Option<&'static str> {
    headers.get("grpc-status").map(|value| {
        match value
            .to_str()
            .ok()
            .and_then(|text| text.trim().parse::<u32>().ok())
        {
            Some(number) => grpc_code_name(number),
            None => NO_STATUS_REPORTED,
        }
    })
}

/// The canonical lowercase name of a gRPC status number.
fn grpc_code_name(number: u32) -> &'static str {
    match number {
        0 => "ok",
        1 => "cancelled",
        2 => "unknown",
        3 => "invalid_argument",
        4 => "deadline_exceeded",
        5 => "not_found",
        6 => "already_exists",
        7 => "permission_denied",
        8 => "resource_exhausted",
        9 => "failed_precondition",
        10 => "aborted",
        11 => "out_of_range",
        12 => "unimplemented",
        13 => "internal",
        14 => "unavailable",
        15 => "data_loss",
        16 => "unauthenticated",
        _ => NO_STATUS_REPORTED,
    }
}

/// The canonical lowercase name of a tonic status code — the same names the numbers map to.
fn tonic_code_name(code: tonic::Code) -> &'static str {
    match code {
        tonic::Code::Ok => "ok",
        tonic::Code::Cancelled => "cancelled",
        tonic::Code::Unknown => "unknown",
        tonic::Code::InvalidArgument => "invalid_argument",
        tonic::Code::DeadlineExceeded => "deadline_exceeded",
        tonic::Code::NotFound => "not_found",
        tonic::Code::AlreadyExists => "already_exists",
        tonic::Code::PermissionDenied => "permission_denied",
        tonic::Code::ResourceExhausted => "resource_exhausted",
        tonic::Code::FailedPrecondition => "failed_precondition",
        tonic::Code::Aborted => "aborted",
        tonic::Code::OutOfRange => "out_of_range",
        tonic::Code::Unimplemented => "unimplemented",
        tonic::Code::Internal => "internal",
        tonic::Code::Unavailable => "unavailable",
        tonic::Code::DataLoss => "data_loss",
        tonic::Code::Unauthenticated => "unauthenticated",
    }
}
