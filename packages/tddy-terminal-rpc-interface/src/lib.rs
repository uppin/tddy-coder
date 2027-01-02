//! The `terminal_session` protocol: what `build.rs` generates from `terminal_session.proto`.

pub mod proto {
    /// The canonical message types plus both service-codegen flavors: the tddy-rpc
    /// `TerminalSessionService` trait / `TerminalSessionServiceServer` (LiveKit, stdio) and the
    /// `TerminalSessionServiceTonicAdapter` that delegates one implementation of that trait to the
    /// tonic server trait in [`tonic_terminal_session`].
    pub mod terminal_session {
        include!(concat!(env!("OUT_DIR"), "/terminal_session.rs"));
    }

    /// Tonic-generated gRPC / Connect-HTTP server and client for `terminal_session.proto`, sharing
    /// [`terminal_session`]'s message types via `extern_path`.
    ///
    /// Kept in its own module because tonic-build emits a `TerminalSessionService` trait of its own:
    /// the two flavors share the proto's name and would collide in one namespace. The adapter above
    /// reaches this one through `terminal_session_service_server::TerminalSessionService`.
    pub mod tonic_terminal_session {
        #![allow(unused_imports, clippy::all)]
        include!(concat!(
            env!("OUT_DIR"),
            "/tonic_terminal_session/terminal_session.rs"
        ));
    }
}

/// Serialized `FileDescriptorSet` for gRPC reflection (merged at the daemon host with
/// `tddy-service`'s set).
pub static TERMINAL_SESSION_DESCRIPTOR_BYTES: &[u8] = include_bytes!(concat!(
    env!("OUT_DIR"),
    "/terminal_session_descriptors.bin"
));
