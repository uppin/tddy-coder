//! tddy-livekit: LiveKit RPC transport for tddy-coder.
//!
//! Custom protobuf-based RPC over LiveKit data channels.
//! Thin transport adapter — delegates to tddy-rpc for generic dispatch.

// The interface: the `tddy_livekit_api` crate, built from the `api/` directory beside this
// one. Its names stay reachable at the paths they had.
pub use tddy_livekit_api::api;

pub mod bridge;
pub mod broadcast;
pub mod chunking;
pub mod client;
pub mod client_connect;
pub mod client_factory;
pub mod envelope;
pub mod participant;
mod projects_registry;
pub mod room_connector;
pub mod room_metadata;
pub mod room_options;
pub mod room_roster;
pub mod rpc_log;
pub mod server_api_url;
pub mod serving_room;
#[cfg(test)]
pub mod test_util;
pub mod token;
pub mod webrtc_runtime;

/// The RPC envelope (`RpcRequest`/`RpcResponse`/...) is compiled once in `tddy-rpc` and shared by
/// every transport — re-exported here so existing `crate::proto::*` paths keep resolving.
pub mod proto {
    pub use tddy_rpc::envelope::*;
}

pub use bridge::{RpcBridge, RpcResult, RpcService};
pub use broadcast::{
    BroadcastChannel, BroadcastError, BroadcastMessage, BroadcastPublisher,
    MAX_BROADCAST_PAYLOAD_BYTES,
};
pub use client::{BidiStreamSender, RpcClient};
pub use client_connect::{connect_client, ConnectError, ConnectedClient};
pub use client_factory::LiveKitRpcClientFactory;
pub use envelope::{decode_request, encode_request, encode_response, response_from_result};
pub use livekit::prelude::RoomOptions;
pub use livekit::webrtc::prelude::ContinualGatheringPolicy;
pub use participant::{
    merge_participant_metadata_json, owned_project_count_for_projects_dir,
    spawn_local_participant_metadata_watcher, JoinedParticipant, LiveKitParticipant, Watched,
    OWNED_PROJECT_COUNT_METADATA_KEY,
};
pub use room_metadata::{livekit_http_url, RoomMetadataClient};
pub use room_options::tddy_room_options;
pub use tddy_rpc::Status;
pub use token::{TokenGenerator, DEFAULT_LIVEKIT_JWT_TTL_SECS};
pub use webrtc_runtime::pin_webrtc_runtime;
