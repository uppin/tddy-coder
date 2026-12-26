//! The `StdioFraming` port for tests: the same length-prefixed frames as `tddy-stdio`, pumped by
//! the engines `tddy-rpc` already has.

use std::process::Stdio;
use std::sync::Arc;

use tddy_rpc::client_engine::ClientEngine;
use tddy_rpc::envelope::{self, RpcRequest, RpcResponse};
use tddy_rpc::server_engine::ServerEngine;
use tddy_rpc::transport::{encode_frame, FrameDecoder, FrameKind};
use tddy_rpc::{RequestTransport, RpcClientTransport, RpcService, Status};
use tddy_stdio_contract::{
    BidiSender, BidiStream, Framing, Reader, StdioClient, StdioConnection, StdioFraming, Writer,
};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::process::{Child, Command};
use tokio::sync::{mpsc, oneshot};
use tokio::task::JoinHandle;

const PEER: &str = "peer";
const CLIENT_IDENTITY: &str = "stdio-test-client";
const QUEUE_CAPACITY: usize = 256;
const READ_BUFFER_SIZE: usize = 8192;

/// The framing a test hands to code that takes the port.
pub fn framing() -> Framing {
    Arc::new(TestFraming)
}

#[derive(Debug)]
struct TestFraming;

impl StdioFraming for TestFraming {
    fn open(
        &self,
        reader: Reader,
        writer: Writer,
        service: Arc<dyn RpcService>,
        transport: RequestTransport,
    ) -> StdioConnection {
        let (frame_tx, frame_rx) = mpsc::channel(QUEUE_CAPACITY);
        let (started_tx, started) = oneshot::channel();
        let client = Arc::new(TestClient {
            engine: ClientEngine::new(CLIENT_IDENTITY),
            frames: frame_tx.clone(),
        });
        let server = ServerEngine::new(service, transport);
        let run = pump(
            reader,
            writer,
            (frame_tx, frame_rx),
            server,
            Arc::clone(&client),
            started_tx,
        );
        StdioConnection {
            client,
            run: Box::pin(run),
            started,
        }
    }
}

async fn pump(
    mut reader: Reader,
    writer: Writer,
    (frame_tx, frame_rx): (mpsc::Sender<Vec<u8>>, mpsc::Receiver<Vec<u8>>),
    server: ServerEngine<Arc<dyn RpcService>>,
    client: Arc<TestClient>,
    started: oneshot::Sender<()>,
) {
    let (response_tx, response_rx) = mpsc::channel::<(String, RpcResponse)>(QUEUE_CAPACITY);
    let responses = tokio::spawn(frame_responses(response_rx, frame_tx));
    let write_loop = tokio::spawn(write_frames(writer, frame_rx));
    let _ = started.send(());

    let mut decoder = FrameDecoder::new();
    let mut buffer = [0u8; READ_BUFFER_SIZE];
    loop {
        let read = match reader.read(&mut buffer).await {
            Ok(0) | Err(_) => break,
            Ok(read) => read,
        };
        decoder.feed(&buffer[..read]);
        while let Some((kind, payload)) = decoder.next_frame() {
            match kind {
                FrameKind::Request => {
                    if let Ok(request) = envelope::decode_request(&payload) {
                        server.on_request(PEER, request, response_tx.clone()).await;
                    }
                }
                FrameKind::Response => {
                    if let Ok(response) = envelope::decode_response(&payload) {
                        client.engine.on_response(response).await;
                    }
                }
            }
        }
    }

    drop(response_tx);
    let _ = responses.await;
    write_loop.abort();
}

/// Frames the hosted service's answers, until it has none left or the channel closes.
async fn frame_responses(
    mut responses: mpsc::Receiver<(String, RpcResponse)>,
    frames: mpsc::Sender<Vec<u8>>,
) {
    while let Some((_peer, response)) = responses.recv().await {
        if let Ok(payload) = envelope::encode_response(response) {
            let frame = encode_frame(FrameKind::Response, &payload);
            if frames.send(frame).await.is_err() {
                break;
            }
        }
    }
}

/// The one writer of the channel, so frames never interleave.
async fn write_frames(mut writer: Writer, mut frames: mpsc::Receiver<Vec<u8>>) {
    while let Some(frame) = frames.recv().await {
        if writer.write_all(&frame).await.is_err() || writer.flush().await.is_err() {
            break;
        }
    }
}

struct TestClient {
    engine: ClientEngine,
    frames: mpsc::Sender<Vec<u8>>,
}

impl TestClient {
    async fn send(&self, request: RpcRequest) -> Result<(), Status> {
        let payload = envelope::encode_request(request).map_err(Status::internal)?;
        self.frames
            .send(encode_frame(FrameKind::Request, &payload))
            .await
            .map_err(|_| Status::internal("stdio channel closed"))
    }

    async fn send_all(
        &self,
        request_id: i32,
        service: &str,
        method: &str,
        payloads: Vec<Vec<u8>>,
    ) -> Result<(), Status> {
        if payloads.is_empty() {
            let request = self
                .engine
                .build_request(request_id, service, method, Vec::new(), true);
            return self.send(request).await;
        }
        let count = payloads.len();
        for (index, payload) in payloads.into_iter().enumerate() {
            let end_of_stream = index + 1 == count;
            let request = if index == 0 {
                self.engine
                    .build_request(request_id, service, method, payload, end_of_stream)
            } else {
                self.engine
                    .build_continuation(request_id, payload, end_of_stream)
            };
            self.send(request).await?;
        }
        Ok(())
    }
}

#[async_trait::async_trait]
impl RpcClientTransport for TestClient {
    async fn call_unary(
        &self,
        service: &str,
        method: &str,
        request_bytes: Vec<u8>,
    ) -> Result<Vec<u8>, Status> {
        let (request, answer) = self.engine.begin_unary(service, method, request_bytes);
        self.send(request).await?;
        answer
            .await
            .map_err(|_| Status::internal("response channel closed"))?
    }

    async fn call_server_stream(
        &self,
        service: &str,
        method: &str,
        request_bytes: Vec<u8>,
    ) -> Result<mpsc::Receiver<Result<Vec<u8>, Status>>, Status> {
        let (request, answers) = self.engine.begin_stream(service, method, request_bytes);
        self.send(request).await?;
        Ok(answers)
    }

    async fn call_client_stream(
        &self,
        service: &str,
        method: &str,
        request_bytes_list: Vec<Vec<u8>>,
    ) -> Result<Vec<u8>, Status> {
        let (request_id, answer) = self.engine.register_unary(service, method);
        self.send_all(request_id, service, method, request_bytes_list)
            .await?;
        answer
            .await
            .map_err(|_| Status::internal("response channel closed"))?
    }

    async fn call_bidi_stream(
        &self,
        service: &str,
        method: &str,
        request_bytes_list: Vec<Vec<u8>>,
    ) -> Result<mpsc::Receiver<Result<Vec<u8>, Status>>, Status> {
        let (request_id, answers) = self.engine.register_stream(service, method);
        self.send_all(request_id, service, method, request_bytes_list)
            .await?;
        Ok(answers)
    }
}

impl StdioClient for TestClient {
    fn start_bidi_stream(&self, service: &str, method: &str) -> Result<BidiStream<'_>, Status> {
        let (request_id, answers) = self.engine.register_stream(service, method);
        let sender = TestBidiSender {
            client: self,
            request_id,
            service: service.to_string(),
            method: method.to_string(),
            is_first: true,
        };
        Ok((Box::new(sender), answers))
    }
}

struct TestBidiSender<'a> {
    client: &'a TestClient,
    request_id: i32,
    service: String,
    method: String,
    is_first: bool,
}

#[async_trait::async_trait]
impl BidiSender for TestBidiSender<'_> {
    async fn send(&mut self, request_bytes: Vec<u8>, end_of_stream: bool) -> Result<(), Status> {
        let request = if self.is_first {
            self.client.engine.build_request(
                self.request_id,
                &self.service,
                &self.method,
                request_bytes,
                end_of_stream,
            )
        } else {
            self.client
                .engine
                .build_continuation(self.request_id, request_bytes, end_of_stream)
        };
        self.is_first = false;
        self.client.send(request).await
    }
}

/// A child process spoken to over its stdin and stdout, as `tddy_stdio::spawn_child_endpoint`
/// does it. Dropping this kills the child and stops the loop.
pub struct ChildEndpoint {
    pub client: Arc<dyn StdioClient>,
    child: Child,
    run: JoinHandle<()>,
}

impl Drop for ChildEndpoint {
    fn drop(&mut self) {
        let _ = self.child.start_kill();
        self.run.abort();
    }
}

/// Spawn `command` with piped stdio, hosting `service` for the calls the child makes back.
pub async fn spawn_child_endpoint(
    mut command: Command,
    service: impl RpcService,
) -> std::io::Result<ChildEndpoint> {
    command.stdin(Stdio::piped()).stdout(Stdio::piped());
    let mut child = command.spawn()?;
    // Guaranteed present: both were just configured as pipes.
    let stdin = child.stdin.take().expect("piped stdin");
    let stdout = child.stdout.take().expect("piped stdout");
    let connection = framing().open(
        Box::new(stdout),
        Box::new(stdin),
        Arc::new(service),
        RequestTransport::Pipe,
    );
    Ok(ChildEndpoint {
        client: connection.client,
        child,
        run: tokio::spawn(connection.run),
    })
}
