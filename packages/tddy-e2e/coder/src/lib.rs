//! E2E rig of `tddy-coder`: starts the program and drives it as a remote client does, over gRPC and stdio.
//!
//! It links the wire protocol and nothing else of this repository.

mod coder_process;
mod remote_stream;
pub mod stdio;

pub use coder_process::{a_coder, CoderLaunch, CoderProcess};
pub use remote_stream::{RemoteStream, WorkflowRun};
