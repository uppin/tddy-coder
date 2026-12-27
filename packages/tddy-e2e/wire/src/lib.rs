//! Wire-protocol types of the programs the e2e rigs drive.
//!
//! An e2e rig links this and no other crate of the repository, so building one never compiles the code under test.

/// `tddy.v1.TddyRemote`: the remote control of `tddy-coder`.
pub mod remote {
    tonic::include_proto!("tddy.v1");
}

/// `terminal.TerminalService`: the terminal of `tddy-coder`, as bytes in both directions.
pub mod terminal {
    tonic::include_proto!("terminal");
}

/// The envelope a call travels in over a byte stream (`tddy-coder --stdio`).
pub mod envelope {
    tonic::include_proto!("rpc");
}
