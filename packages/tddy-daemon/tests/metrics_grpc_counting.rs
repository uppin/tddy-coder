//! The local Unix socket's gRPC calls are counted exactly once, under the same contract the
//! instrumented engine records its calls with — service, method, gRPC status, `listener="local"`.

use std::collections::VecDeque;
use std::pin::Pin;
use std::sync::Arc;
use std::task::{Context, Poll};

use http::Request;
use http_body::Body;
use tddy_daemon::metrics_grpc::CountGrpcCalls;
use tonic::body::BoxBody;
use tower::{Layer, Service, ServiceExt};

/// What the fake server answers with: the response shapes tonic's generated servers produce.
#[derive(Clone)]
enum Scripted {
    /// A unary answer: a framed message, then trailers carrying grpc-status 0.
    UnaryOk,
    /// A refusal before any message was produced: grpc-status in the headers, empty body.
    Refused,
    /// A stream: one message now, then silence — no trailers, no end, until dropped.
    StreamStuckAfterFirstMessage,
}

/// A minimal stand-in for a generated tonic server, answering with exactly the shapes tonic
/// produces — so the layer is exercised against the real contract without a real proto.
#[derive(Clone)]
struct FakeGrpcServer {
    behavior: Scripted,
}

impl Service<Request<BoxBody>> for FakeGrpcServer {
    type Response = http::Response<BoxBody>;
    type Error = std::convert::Infallible;
    type Future = std::future::Ready<Result<Self::Response, Self::Error>>;

    fn poll_ready(&mut self, _cx: &mut Context<'_>) -> Poll<Result<(), Self::Error>> {
        Poll::Ready(Ok(()))
    }

    fn call(&mut self, request: Request<BoxBody>) -> Self::Future {
        let path = request.uri().path().to_string();
        let response = match self.behavior {
            Scripted::UnaryOk => a_response(
                &path,
                &[],
                ScriptedBody::finished(vec![a_grpc_message()], Some(the_ok_trailers())),
            ),
            Scripted::Refused => a_response(
                &path,
                &[("grpc-status", "5")],
                ScriptedBody::finished(vec![], None),
            ),
            Scripted::StreamStuckAfterFirstMessage => a_response(
                &path,
                &[],
                ScriptedBody::stuck_after(vec![a_grpc_message()]),
            ),
        };
        std::future::ready(Ok(response))
    }
}

fn a_response(
    _path: &str,
    headers: &[(&'static str, &'static str)],
    body: BoxBody,
) -> http::Response<BoxBody> {
    let mut builder = http::Response::builder()
        .status(200)
        .header("content-type", "application/grpc");
    for (name, value) in headers {
        builder = builder.header(*name, *value);
    }
    builder.body(body).expect("a well-formed gRPC response")
}

/// A body scripted by the test: data frames in order, then optional trailers — or a stream that
/// stops answering after its data, which is how a call the client abandoned sits.
struct ScriptedBody {
    script: std::sync::Mutex<Play>,
}

enum Play {
    Running {
        data: VecDeque<bytes::Bytes>,
        trailers: Option<http::HeaderMap>,
        stuck: bool,
    },
}

impl ScriptedBody {
    fn finished(data: Vec<bytes::Bytes>, trailers: Option<http::HeaderMap>) -> BoxBody {
        BoxBody::new(Self {
            script: std::sync::Mutex::new(Play::Running {
                data: data.into(),
                trailers,
                stuck: false,
            }),
        })
    }

    fn stuck_after(data: Vec<bytes::Bytes>) -> BoxBody {
        BoxBody::new(Self {
            script: std::sync::Mutex::new(Play::Running {
                data: data.into(),
                trailers: None,
                stuck: true,
            }),
        })
    }
}

impl Body for ScriptedBody {
    type Data = bytes::Bytes;
    type Error = tonic::Status;

    fn poll_frame(
        self: Pin<&mut Self>,
        _cx: &mut Context<'_>,
    ) -> Poll<Option<Result<http_body::Frame<Self::Data>, Self::Error>>> {
        let mut script = self.script.lock().expect("a scripted body's lock");
        let Play::Running {
            data,
            trailers,
            stuck,
        } = &mut *script;
        if let Some(bytes) = data.pop_front() {
            return Poll::Ready(Some(Ok(http_body::Frame::data(bytes))));
        }
        if let Some(trailers) = trailers.take() {
            return Poll::Ready(Some(Ok(http_body::Frame::trailers(trailers))));
        }
        if *stuck {
            return Poll::Pending;
        }
        Poll::Ready(None)
    }
}

/// One gRPC message frame: uncompressed, empty payload — the fake server parses nothing.
fn a_grpc_message() -> bytes::Bytes {
    bytes::Bytes::from_static(&[0x00, 0x00, 0x00, 0x00, 0x00])
}

/// The trailers a successful gRPC call ends with.
fn the_ok_trailers() -> http::HeaderMap {
    let mut trailers = http::HeaderMap::new();
    trailers.insert("grpc-status", http::HeaderValue::from_static("0"));
    trailers
}

fn a_call(path: &'static str) -> Request<BoxBody> {
    http::Request::builder()
        .method("POST")
        .uri(format!("http://localhost{path}"))
        .header("content-type", "application/grpc")
        .body(tonic::body::empty_body())
        .expect("a well-formed gRPC request")
}

async fn answered_call(
    metrics: &Arc<tddy_metrics::DaemonMetrics>,
    behavior: Scripted,
    path: &'static str,
) -> http::Response<BoxBody> {
    CountGrpcCalls::new(Arc::clone(metrics))
        .layer(FakeGrpcServer { behavior })
        .oneshot(a_call(path))
        .await
        .expect("the fake server cannot fail")
}

/// The value of the `tddy_rpc_requests_total` sample of the one call these tests make.
fn the_count(metrics: &tddy_metrics::DaemonMetrics, method: &str, code: &str) -> Option<String> {
    metrics
        .encode()
        .lines()
        .find(|l| {
            l.starts_with("tddy_rpc_requests_total{")
                && l.contains("service=\"test.EchoService\"")
                && l.contains(&format!("method=\"{method}\""))
                && l.contains(&format!("code=\"{code}\""))
                && l.contains("listener=\"local\"")
        })
        .and_then(|l| l.rsplit(' ').next().map(str::to_string))
}

/// How many `tddy_rpc_requests_total` samples the registry exposes for `method` — every code —
/// so a test that expects one count can prove nothing else was recorded.
fn every_count_for(metrics: &tddy_metrics::DaemonMetrics, method: &str) -> usize {
    metrics
        .encode()
        .lines()
        .filter(|l| {
            l.starts_with("tddy_rpc_requests_total{") && l.contains(&format!("method=\"{method}\""))
        })
        .count()
}

/// Read a body to its end and hand back the trailers it ended with, if any. The scripted body
/// answers every poll at once, so the loop makes progress without a waker to wake it.
async fn the_trailers(mut body: BoxBody) -> Option<http::HeaderMap> {
    loop {
        let frame = std::future::poll_fn(|cx| match Pin::new(&mut body).poll_frame(cx) {
            Poll::Pending => Poll::Pending,
            Poll::Ready(None) => Poll::Ready(None),
            Poll::Ready(Some(Ok(frame))) => Poll::Ready(Some(frame)),
            Poll::Ready(Some(Err(_))) => Poll::Ready(None),
        })
        .await?;
        if let Some(trailers) = frame.trailers_ref() {
            return Some(trailers.clone());
        }
        tokio::task::yield_now().await;
    }
}

#[tokio::test]
async fn an_answered_unary_call_is_counted_ok_once() {
    // Given the wrapped server on the daemon's metrics
    let metrics = metrics_for_tests();

    // When a unary call is answered and its body is read to the end
    let response = answered_call(&metrics, Scripted::UnaryOk, "/test.EchoService/Echo").await;
    let trailers = the_trailers(response.into_body()).await;

    // Then the call is counted once, as ok, on the local listener
    assert_eq!(
        (
            the_count(&metrics, "Echo", "ok"),
            every_count_for(&metrics, "Echo")
        ),
        (Some("1".to_string()), 1)
    );
    assert!(
        trailers.is_some(),
        "the unary answer ends with trailers carrying its status"
    );
}

#[tokio::test]
async fn a_refused_unary_call_is_counted_under_its_status_once() {
    // Given the wrapped server on the daemon's metrics
    let metrics = metrics_for_tests();

    // When a unary call is refused before any message is produced
    let response = answered_call(&metrics, Scripted::Refused, "/test.EchoService/Echo").await;

    // Then the trailers-only refusal is counted once, from its headers, as not_found
    assert_eq!(
        (
            the_count(&metrics, "Echo", "not_found"),
            every_count_for(&metrics, "Echo")
        ),
        (Some("1".to_string()), 1)
    );
    assert!(
        response.headers().contains_key("grpc-status"),
        "a refusal before any message is trailers-only: the status rides in the headers"
    );
}

#[tokio::test]
async fn a_server_stream_that_ends_is_counted_ok_once() {
    // Given the wrapped server on the daemon's metrics
    let metrics = metrics_for_tests();

    // When a server stream is answered and read to its trailers
    let response = answered_call(
        &metrics,
        Scripted::UnaryOk, // the same shape: data, then an ok trailer
        "/test.EchoService/EchoServerStream",
    )
    .await;
    let trailers = the_trailers(response.into_body()).await;

    // Then the stream's one call is counted once, as ok, at its end
    assert_eq!(
        (
            the_count(&metrics, "EchoServerStream", "ok"),
            every_count_for(&metrics, "EchoServerStream")
        ),
        (Some("1".to_string()), 1)
    );
    assert!(trailers.is_some(), "the stream ends with trailers");
}

#[tokio::test]
async fn a_stream_the_caller_walks_away_from_is_counted_cancelled_once() {
    // Given the wrapped server on the daemon's metrics, its stream never ending
    let metrics = metrics_for_tests();

    // When the caller takes the stream's first message and drops the body before any status
    let response = answered_call(
        &metrics,
        Scripted::StreamStuckAfterFirstMessage,
        "/test.EchoService/EchoServerStream",
    )
    .await;
    let mut body = response.into_body();
    let first = std::future::poll_fn(|cx| Pin::new(&mut body).poll_frame(cx)).await;
    assert!(
        matches!(first, Some(Ok(frame)) if frame.is_data()),
        "the first message arrives at once"
    );
    drop(body);

    // Then the abandoned call is counted once, as cancelled, and never as ok
    assert_eq!(
        (
            the_count(&metrics, "EchoServerStream", "cancelled"),
            every_count_for(&metrics, "EchoServerStream")
        ),
        (Some("1".to_string()), 1)
    );
    assert_eq!(the_count(&metrics, "EchoServerStream", "ok"), None);
}

#[tokio::test]
async fn one_call_is_counted_exactly_once() {
    // Given the wrapped server on a fresh registry
    let metrics = metrics_for_tests();

    // When exactly one unary call is made and answered
    let response = answered_call(&metrics, Scripted::UnaryOk, "/test.EchoService/Echo").await;
    let _ = the_trailers(response.into_body()).await;

    // Then the registry holds one `tddy_rpc_requests_total` sample and no other sample of the
    // family — one call, one record, no matter how the labels split
    let samples = metrics
        .encode()
        .lines()
        .filter(|l| l.starts_with("tddy_rpc_requests_total{"))
        .count();
    assert_eq!(samples, 1, "{}", metrics.encode());
    assert_eq!(the_count(&metrics, "Echo", "ok"), Some("1".to_string()));
}

fn metrics_for_tests() -> Arc<tddy_metrics::DaemonMetrics> {
    Arc::new(tddy_metrics::DaemonMetrics::new("test"))
}
