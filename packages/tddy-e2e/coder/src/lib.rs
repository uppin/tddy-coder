//! E2E rig of `tddy-coder`: starts the program and drives it as a remote client does, over gRPC and stdio, or as a person
//! at its terminal does.
//!
//! It links the wire protocol and the screen reader, and nothing else of this repository.

mod coder_process;
mod own_terminal;
mod remote_stream;
pub mod stdio;
mod terminal;

pub use coder_process::{a_coder, CoderLaunch, CoderProcess, Seat};
pub use remote_stream::{RemoteStream, WorkflowRun};
pub use terminal::{Frame, Key, Terminal};
