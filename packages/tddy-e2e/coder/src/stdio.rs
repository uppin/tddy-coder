//! Client of the framed RPC protocol `tddy-coder --stdio` serves on its stdin and stdout.
//!
//! A frame is a 4-byte big-endian length, one kind byte (0 a request, 1 a response) and the payload, an `RpcRequest` or an
//! `RpcResponse`; the length counts the kind byte and the payload. This is a second implementation of the protocol on
//! purpose: linking the program's own would compile the code under test into the rig, and would hide a change to the wire.

use prost::Message;
use tddy_e2e_wire::envelope::{CallMetadata, RpcRequest, RpcResponse};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio::sync::mpsc;

const REQUEST: u8 = 0;
const RESPONSE: u8 = 1;
/// Every request of the call carries this id, as the protocol asks.
const REQUEST_ID: i32 = 1;
/// A stdio channel is one connection of one client: nothing else shares it, and the program echoes the epoch back, so a
/// fixed epoch is enough.
const CLIENT_EPOCH: u32 = 1;
const CHANNEL_CAPACITY: usize = 64;

/// One bidirectional call: request messages go in, response messages come out, each an encoded protobuf message.
#[derive(Debug)]
pub struct Call {
    /// Messages for the server. The first one opens the call.
    pub requests: mpsc::Sender<Vec<u8>>,
    /// Messages of the server, or the error that ended the call. Closed when the server ends it.
    pub responses: mpsc::Receiver<Result<Vec<u8>, String>>,
}

/// Starts a bidirectional call of `service`/`method` over the byte channel. It is the only call on the channel.
///
/// Dropping the request sender ends the call from this side: the last request carries `end_of_stream`.
pub fn open_call<R, W>(from_server: R, to_server: W, service: &str, method: &str) -> Call
where
    R: AsyncRead + Unpin + Send + 'static,
    W: AsyncWrite + Unpin + Send + 'static,
{
    let (requests, outgoing) = mpsc::channel(CHANNEL_CAPACITY);
    let (incoming, responses) = mpsc::channel(CHANNEL_CAPACITY);
    let opening = CallMetadata {
        service: service.to_string(),
        method: method.to_string(),
    };
    tokio::spawn(send_requests(to_server, outgoing, opening));
    tokio::spawn(receive_responses(from_server, incoming));
    Call {
        requests,
        responses,
    }
}

async fn send_requests<W>(
    mut to_server: W,
    mut messages: mpsc::Receiver<Vec<u8>>,
    opening: CallMetadata,
) where
    W: AsyncWrite + Unpin,
{
    let mut opening = Some(opening);
    while let Some(message) = messages.recv().await {
        let request = RpcRequest {
            request_id: REQUEST_ID,
            request_message: message,
            call_metadata: opening.take(),
            client_epoch: CLIENT_EPOCH,
            ..Default::default()
        };
        if write_frame(&mut to_server, REQUEST, &request)
            .await
            .is_err()
        {
            return;
        }
    }
    if opening.is_some() {
        return;
    }
    let closing = RpcRequest {
        request_id: REQUEST_ID,
        end_of_stream: true,
        client_epoch: CLIENT_EPOCH,
        ..Default::default()
    };
    let _ = write_frame(&mut to_server, REQUEST, &closing).await;
}

async fn write_frame<W, M>(to: &mut W, kind: u8, message: &M) -> std::io::Result<()>
where
    W: AsyncWrite + Unpin,
    M: Message,
{
    let payload = message.encode_to_vec();
    let mut frame = ((payload.len() + 1) as u32).to_be_bytes().to_vec();
    frame.push(kind);
    frame.extend(payload);
    to.write_all(&frame).await?;
    to.flush().await
}

async fn receive_responses<R>(mut from_server: R, incoming: mpsc::Sender<Result<Vec<u8>, String>>)
where
    R: AsyncRead + Unpin,
{
    loop {
        let response = match next_response(&mut from_server).await {
            Ok(Some(response)) => response,
            Ok(None) => return,
            Err(error) => {
                let _ = incoming.send(Err(error)).await;
                return;
            }
        };
        if let Some(error) = response.error {
            let _ = incoming
                .send(Err(format!("{}: {}", error.code, error.message)))
                .await;
            return;
        }
        let closing_only = response.end_of_stream && response.response_message.is_empty();
        if !closing_only && incoming.send(Ok(response.response_message)).await.is_err() {
            return;
        }
        if response.end_of_stream {
            return;
        }
    }
}

/// The next response frame, or `None` when the server has closed the channel. Bytes that are no response frame are an
/// error: a stray write on the channel is never skipped.
async fn next_response<R>(from_server: &mut R) -> Result<Option<RpcResponse>, String>
where
    R: AsyncRead + Unpin,
{
    let length = match from_server.read_u32().await {
        Ok(length) => length as usize,
        Err(error) if error.kind() == std::io::ErrorKind::UnexpectedEof => return Ok(None),
        Err(error) => return Err(format!("reading a frame: {error}")),
    };
    if length == 0 {
        return Err("an empty frame".to_string());
    }
    let cut = |error: std::io::Error| format!("reading a frame: {error}");
    // Checked before the body is awaited: the "length" of a stray line of text is in the gigabytes.
    let kind = from_server.read_u8().await.map_err(cut)?;
    if kind != RESPONSE {
        return Err(format!("not a response frame: kind byte {kind}"));
    }
    let mut payload = vec![0; length - 1];
    from_server.read_exact(&mut payload).await.map_err(cut)?;
    RpcResponse::decode(payload.as_slice())
        .map(Some)
        .map_err(|error| format!("not an RpcResponse: {error}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use pretty_assertions::assert_eq;
    use prost::Message;
    use tddy_e2e_wire::envelope::{CallMetadata, RpcError, RpcRequest, RpcResponse};
    use tokio::io::{AsyncReadExt, AsyncWriteExt, DuplexStream};

    const REQUEST: u8 = 0;
    const RESPONSE: u8 = 1;

    /// The server's end of the channel, read and written byte by byte as the protocol says.
    struct AServer {
        channel: DuplexStream,
    }

    impl AServer {
        fn with_a_call_to(service: &str, method: &str) -> (Self, Call) {
            let (client, channel) = tokio::io::duplex(64 * 1024);
            let (from_server, to_server) = tokio::io::split(client);
            let call = open_call(from_server, to_server, service, method);
            (Self { channel }, call)
        }

        async fn received_request(&mut self) -> RpcRequest {
            let length = self.channel.read_u32().await.expect("frame length") as usize;
            let mut body = vec![0; length];
            self.channel.read_exact(&mut body).await.expect("frame");
            assert_eq!(body[0], REQUEST, "kind byte");
            RpcRequest::decode(&body[1..]).expect("RpcRequest")
        }

        async fn respond(&mut self, response: RpcResponse) {
            self.channel
                .write_all(&frame(RESPONSE, &response))
                .await
                .expect("write response");
        }
    }

    fn frame(kind: u8, response: &RpcResponse) -> Vec<u8> {
        let payload = response.encode_to_vec();
        let mut frame = ((payload.len() + 1) as u32).to_be_bytes().to_vec();
        frame.push(kind);
        frame.extend(payload);
        frame
    }

    fn a_response_to(request: &RpcRequest, message: &[u8]) -> RpcResponse {
        RpcResponse {
            request_id: request.request_id,
            client_epoch: request.client_epoch,
            response_message: message.to_vec(),
            ..Default::default()
        }
    }

    #[tokio::test]
    async fn the_first_message_opens_the_call_by_name_and_the_next_ones_continue_it() {
        // Given
        let (mut server, call) = AServer::with_a_call_to("a.Service", "Talk");

        // When
        call.requests.send(b"one".to_vec()).await.unwrap();
        call.requests.send(b"two".to_vec()).await.unwrap();

        // Then
        let opening = server.received_request().await;
        let continuation = server.received_request().await;
        assert_eq!(
            opening.call_metadata,
            Some(CallMetadata {
                service: "a.Service".to_string(),
                method: "Talk".to_string(),
            })
        );
        assert_eq!(opening.request_message, b"one");
        assert_eq!(
            continuation,
            RpcRequest {
                request_message: b"two".to_vec(),
                call_metadata: None,
                ..opening
            }
        );
    }

    #[tokio::test]
    async fn responses_arrive_whole_and_in_order_however_the_bytes_are_cut() {
        // Given
        let (mut server, mut call) = AServer::with_a_call_to("a.Service", "Talk");
        call.requests.send(b"hello".to_vec()).await.unwrap();
        let request = server.received_request().await;

        // When
        let mut bytes = frame(RESPONSE, &a_response_to(&request, b"first"));
        bytes.extend(frame(RESPONSE, &a_response_to(&request, b"second")));
        for piece in bytes.chunks(3) {
            server.channel.write_all(piece).await.unwrap();
            server.channel.flush().await.unwrap();
            tokio::task::yield_now().await;
        }

        // Then
        assert_eq!(call.responses.recv().await, Some(Ok(b"first".to_vec())));
        assert_eq!(call.responses.recv().await, Some(Ok(b"second".to_vec())));
    }

    #[tokio::test]
    async fn an_empty_closing_response_ends_the_call_and_is_no_message() {
        // Given
        let (mut server, mut call) = AServer::with_a_call_to("a.Service", "Talk");
        call.requests.send(b"hello".to_vec()).await.unwrap();
        let request = server.received_request().await;

        // When
        server
            .respond(RpcResponse {
                end_of_stream: true,
                ..a_response_to(&request, b"")
            })
            .await;

        // Then
        assert_eq!(call.responses.recv().await, None);
    }

    #[tokio::test]
    async fn an_error_of_the_server_reaches_the_caller_with_its_code_and_message() {
        // Given
        let (mut server, mut call) = AServer::with_a_call_to("a.Service", "Talk");
        call.requests.send(b"hello".to_vec()).await.unwrap();
        let request = server.received_request().await;

        // When
        server
            .respond(RpcResponse {
                error: Some(RpcError {
                    code: "UNIMPLEMENTED".to_string(),
                    message: "no such method".to_string(),
                    ..Default::default()
                }),
                end_of_stream: true,
                ..a_response_to(&request, b"")
            })
            .await;

        // Then
        assert_eq!(
            call.responses.recv().await,
            Some(Err("UNIMPLEMENTED: no such method".to_string()))
        );
        assert_eq!(call.responses.recv().await, None);
    }

    #[tokio::test]
    async fn bytes_that_are_no_response_frame_are_an_error_and_not_skipped() {
        // Given
        let (mut server, mut call) = AServer::with_a_call_to("a.Service", "Talk");
        call.requests.send(b"hello".to_vec()).await.unwrap();
        server.received_request().await;

        // When — a whole frame whose kind is no response
        server.channel.write_all(b"\0\0\0\x05oops!").await.unwrap();

        // Then
        assert_eq!(
            call.responses.recv().await,
            Some(Err("not a response frame: kind byte 111".to_string()))
        );
    }

    #[tokio::test]
    async fn a_stray_line_of_text_is_named_at_once() {
        // Given
        let (mut server, mut call) = AServer::with_a_call_to("a.Service", "Talk");
        call.requests.send(b"hello".to_vec()).await.unwrap();
        server.received_request().await;

        // When — a line on stdout, as a log or a terminal write would leave it, with nothing after it
        server.channel.write_all(b"warning: x\n").await.unwrap();

        // Then
        let reported =
            tokio::time::timeout(std::time::Duration::from_secs(5), call.responses.recv())
                .await
                .expect("the stray line is reported without waiting for more bytes");
        assert_eq!(
            reported,
            Some(Err("not a response frame: kind byte 105".to_string()))
        );
    }
}
