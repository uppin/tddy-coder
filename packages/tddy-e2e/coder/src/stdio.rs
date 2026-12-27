//! Client of the framed RPC protocol `tddy-coder --stdio` serves on its stdin and stdout.
//!
//! A frame is a 4-byte big-endian length, one kind byte (0 a request, 1 a response) and the payload, an `RpcRequest` or an
//! `RpcResponse`; the length counts the kind byte and the payload. This is a second implementation of the protocol on
//! purpose: linking the program's own would compile the code under test into the rig, and would hide a change to the wire.

use tokio::io::{AsyncRead, AsyncWrite};
use tokio::sync::mpsc;

/// One bidirectional call: request messages go in, response messages come out, each an encoded protobuf message.
#[derive(Debug)]
pub struct Call {
    /// Messages for the server. The first one opens the call.
    pub requests: mpsc::Sender<Vec<u8>>,
    /// Messages of the server, or the error that ended the call. Closed when the server ends it.
    pub responses: mpsc::Receiver<Result<Vec<u8>, String>>,
}

/// Starts a bidirectional call of `service`/`method` over the byte channel. It is the only call on the channel.
pub fn open_call<R, W>(_from_server: R, _to_server: W, service: &str, method: &str) -> Call
where
    R: AsyncRead + Unpin + Send + 'static,
    W: AsyncWrite + Unpin + Send + 'static,
{
    // TODO(e2e-rigs coder-rig): implement
    todo!("open {service}/{method}")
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

        // When — a stray line on stdout, as a log or a terminal write would leave it
        server.channel.write_all(b"\0\0\0\x05oops!").await.unwrap();

        // Then
        assert_eq!(
            call.responses.recv().await,
            Some(Err("not a response frame: kind byte 111".to_string()))
        );
    }
}
