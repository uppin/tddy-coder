//! Generic RPC framework — transport-agnostic types and dispatch.

pub mod bridge;
pub mod client_engine;
pub mod envelope;
pub mod instrumented;
pub mod locality;
pub mod loop_watchdog;
pub mod message;
mod peer_forwards;
pub mod server_engine;
pub mod status;
pub mod transport;
pub mod types;

pub use bridge::{
    BidiStreamOutput, MultiRpcService, ResponseBody, RpcBridge, RpcResult, RpcService, ServiceEntry,
};
pub use instrumented::{listeners, InstrumentedRpcService, RpcCall, RpcCallRecorder};
pub use locality::{caller_locality, require_this_machine, CallerLocality};
pub use message::{HttpCaller, RequestMetadata, RequestTransport, RpcMessage};
pub use status::{Code, Status};
pub use transport::RpcClientTransport;
pub use types::{Request, Response, Streaming};
