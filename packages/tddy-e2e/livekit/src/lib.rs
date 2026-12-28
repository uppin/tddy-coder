//! E2E rig of `tddy-coder` in a LiveKit room: the program is one participant, the test another.
//!
//! It links the wire protocol, the `tddy-coder` rig and the LiveKit SDK, and nothing else of this repository.

mod call;
mod chunks;
mod room;

pub use room::{a_room, Guest, Room};
