//! The RPC surfaces of a run, as a port: what it serves on its gRPC port, over stdio, on
//! `--web-port` and in its room.
//!
//! The coder says which presenter, which session entries and which sign-in; the services that
//! answer are built by the binary, behind [`RpcSurfaces`].

use std::sync::Arc;

use tddy_rpc::{MultiRpcService, RpcService, ServiceEntry};

use crate::session_participant::terminal_session_service::SessionTerminals;

/// Opens one view of the run's presenter: its state so far, its live events, its intents. `None`:
/// no presenter answers.
pub type PresenterViews = Arc<dyn Fn() -> Option<tddy_core::ViewConnection> + Send + Sync>;

/// What reads each chunk a served terminal writes.
pub type TerminalOutputHook = Arc<dyn Fn(&[u8]) + Send + Sync>;

/// The presenter a gRPC port serves.
pub struct GrpcSurface {
    pub views: PresenterViews,
    pub mouse: bool,
    /// A daemon run's raw channels, for `PresenterObserver` and `PresenterIntent`. `None` serves
    /// neither.
    pub channels: Option<PresenterChannels>,
}

/// The raw channels of a presenter.
pub struct PresenterChannels {
    pub events: tokio::sync::broadcast::Sender<tddy_core::PresenterEvent>,
    pub intents: std::sync::mpsc::Sender<tddy_core::UserIntent>,
}

/// What a room participant serves.
pub struct RoomSurface {
    pub views: PresenterViews,
    pub mouse: bool,
    pub on_terminal_output: TerminalOutputHook,
    /// The `token.TokenService` of this room. `None` serves none.
    pub token_service: Option<ServiceEntry>,
    /// The session's own coordinates.
    pub session: Vec<ServiceEntry>,
}

/// The GitHub sign-in a web surface serves. It carries a client secret, so it has no `Debug`.
pub enum WebSignIn<'a> {
    /// The in-memory stub. With a `callback_url` it sends the browser straight back there.
    Stub {
        client_id: &'a str,
        codes: Option<&'a str>,
        callback_url: Option<String>,
    },
    /// The redirect flow of a confidential client.
    Confidential {
        client_id: &'a str,
        secret: &'a str,
        redirect_uri: String,
    },
}

/// The RPC surfaces of a run, one per transport, implemented by the binary's wiring.
pub trait RpcSurfaces: Send + Sync {
    /// What the gRPC port serves.
    fn grpc(&self, surface: GrpcSurface) -> tonic::service::Routes;
    /// What `--stdio` serves.
    fn stdio(&self, views: PresenterViews) -> Arc<dyn RpcService>;
    /// What `--web-port` serves. The sign-in holds no session-token signer: it completes no login
    /// and accepts no token.
    fn web(
        &self,
        sign_in: Option<WebSignIn<'_>>,
        token_service: Option<ServiceEntry>,
    ) -> MultiRpcService;
    /// What the room participant serves.
    fn room(&self, surface: RoomSurface) -> MultiRpcService;
    /// `entries`, and a reflection entry that lists them.
    fn session(&self, entries: Vec<ServiceEntry>) -> MultiRpcService;
    /// The `terminal_session.TerminalSessionService` of the session's participant.
    fn terminals(&self, session: SessionTerminals) -> ServiceEntry;
}
