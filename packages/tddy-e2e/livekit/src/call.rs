//! One bidirectional call to another participant, over the room's data channel.
//!
//! Every message is an `RpcRequest` or an `RpcResponse` in packets of the topic `tddy-rpc`. This is a second
//! implementation of the protocol on purpose: linking the program's own would compile the code under test into the rig, and
//! would hide a change to the wire.

use std::sync::Arc;

use livekit::prelude::{DataPacket, ParticipantIdentity, RoomEvent};
use prost::Message;
use tokio::sync::mpsc;

use tddy_e2e_wire::envelope::{CallMetadata, RpcRequest, RpcResponse};

use crate::chunks::Reassembler;

const TOPIC: &str = "tddy-rpc";
/// The only call of its participant, so any id and any epoch do; the program echoes both.
const REQUEST_ID: i32 = 1;
const CLIENT_EPOCH: u32 = 1;
const CHANNEL_CAPACITY: usize = 64;

/// Opens the call. The first message sent starts it at the other side; when the returned sender is dropped the call ends and
/// the participant leaves the room.
pub(crate) fn open<I, O>(
    room: livekit::Room,
    program: ParticipantIdentity,
    service: &str,
    method: &str,
) -> (
    mpsc::Sender<I>,
    mpsc::UnboundedReceiver<Result<O, String>>,
)
where
    I: Message + 'static,
    O: Message + Default + 'static,
{
    let (input, outgoing) = mpsc::channel(CHANNEL_CAPACITY);
    let (incoming, output) = mpsc::unbounded_channel();
    let events = room.subscribe();
    let opening = CallMetadata {
        service: service.to_string(),
        method: method.to_string(),
    };
    tokio::spawn(receive(events, program.clone(), incoming));
    tokio::spawn(send(room, program, opening, outgoing));
    (input, output)
}

async fn send<I: Message>(
    room: livekit::Room,
    program: ParticipantIdentity,
    opening: CallMetadata,
    mut messages: mpsc::Receiver<I>,
) {
    let guest = room.local_participant();
    // Named in every request: the program may get the first one before it has seen this participant join.
    let sender_identity = Some(guest.identity().to_string());
    let publish = |request: RpcRequest| {
        guest.publish_data(DataPacket {
            payload: RpcRequest {
                request_id: REQUEST_ID,
                client_epoch: CLIENT_EPOCH,
                sender_identity: sender_identity.clone(),
                ..request
            }
            .encode_to_vec(),
            topic: Some(TOPIC.to_string()),
            reliable: true,
            destination_identities: vec![program.clone()],
        })
    };
    let mut opening = Some(opening);
    while let Some(message) = messages.recv().await {
        let request = RpcRequest {
            request_message: message.encode_to_vec(),
            call_metadata: opening.take(),
            ..Default::default()
        };
        // A failure closes the channel, which the next message sent by the test reports.
        if publish(request).await.is_err() {
            return;
        }
    }
    let _ = publish(RpcRequest {
        end_of_stream: true,
        ..Default::default()
    })
    .await;
    let _ = room.close().await;
}

async fn receive<O: Message + Default>(
    mut events: mpsc::UnboundedReceiver<RoomEvent>,
    program: ParticipantIdentity,
    incoming: mpsc::UnboundedSender<Result<O, String>>,
) {
    let mut packets = Reassembler::default();
    while let Some(event) = events.recv().await {
        let payload = match event {
            RoomEvent::DataReceived {
                payload,
                topic,
                participant: Some(sender),
                ..
            } if topic.as_deref() == Some(TOPIC) && sender.identity() == program => payload,
            RoomEvent::ParticipantDisconnected(gone) if gone.identity() == program => {
                let _ = incoming.send(Err("the program left the room".to_string()));
                return;
            }
            _ => continue,
        };
        let message = match packets.accept(Arc::unwrap_or_clone(payload)) {
            Ok(Some(message)) => message,
            Ok(None) => continue,
            Err(error) => {
                let _ = incoming.send(Err(error));
                return;
            }
        };
        match response_message(&message) {
            Ok(Some(response)) => {
                if incoming.send(Ok(response)).is_err() {
                    return;
                }
            }
            Ok(None) => return,
            Err(error) => {
                let _ = incoming.send(Err(error));
                return;
            }
        }
    }
}

/// The message of a response, or `None` when the program ended the call.
fn response_message<O: Message + Default>(bytes: &[u8]) -> Result<Option<O>, String> {
    let undecodable = |error: prost::DecodeError| format!("a response that is no protobuf: {error}");
    let response = RpcResponse::decode(bytes).map_err(undecodable)?;
    if let Some(error) = response.error {
        return Err(format!("{}: {}", error.code, error.message));
    }
    if response.end_of_stream && response.response_message.is_empty() {
        return Ok(None);
    }
    O::decode(response.response_message.as_slice())
        .map(Some)
        .map_err(undecodable)
}
