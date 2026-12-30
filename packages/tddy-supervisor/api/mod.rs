//! What a caller of `tddy-supervisor` holds: the spawn requests and their replies, the error, the
//! names of the supervisor's handovers to the processes it starts, and the two ports a caller asks
//! through ([`calls::Supervisors`], [`calls::SupervisorCalls`]).
//!
//! The socket, the protobuf wire form and the descriptor passing stay in `tddy-supervisor`, which
//! implements the ports.

pub mod calls;
pub mod error;
pub mod handover;
pub mod request;
pub mod streamed;
