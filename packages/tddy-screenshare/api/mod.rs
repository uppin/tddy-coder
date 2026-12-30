//! The interface of `tddy-screenshare`: the client port, target/credential types, keysym helper,
//! and readiness/inspect vocabulary.

use std::sync::Arc;

use livekit::prelude::LocalParticipant;
use tddy_rpc::RpcService;

pub use tddy_daemon_extensions::bridge_readiness::{
    read_readiness, write_readiness, AuthenticationRefused, BridgeReadiness, FailureKind,
};
pub use tddy_daemon_extensions::desktop_inspect::{
    read_inspect_report, write_inspect_report, AdvertisedMethod, InspectReport, InspectTarget,
    INSPECT_FLAG,
};

/// What a bridge signs in to a remote desktop with.
///
/// Every field is absent when the target does not ask for it: a VNC server with
/// no authentication needs none, a password-only VNC server needs only `password`,
/// and an RDP desktop needs `username` and `password`, plus `domain` when the
/// account belongs to a Windows domain.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Credentials {
    pub username: Option<String>,
    pub domain: Option<String>,
    pub password: Option<String>,
}

/// Where a bridge connects: a network desktop at `host:port`, optionally naming one device on it.
///
/// `device` is absent for VNC and RDP. A device-scoped protocol (an iOS Simulator, named by its
/// udid) needs it, and `port` is then 0.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ConnectTarget {
    pub host: String,
    pub port: u16,
    pub device: Option<String>,
}

impl ConnectTarget {
    /// A network desktop with no device: what VNC and RDP connect to.
    pub fn network(host: &str, port: u16) -> Self {
        Self {
            host: host.to_owned(),
            port,
            device: None,
        }
    }
}

/// Protocol-agnostic screen-sharing client trait.
///
/// Implemented by `VncClientState` (tddy-vnc) and `RdpClient` (tddy-rdp).
/// The generic bridge runner in `bridge.rs` is parameterised over this trait.
#[async_trait::async_trait]
pub trait ScreenSharingClient: Sized + Send + 'static {
    /// Open a connection to the remote desktop `target` names.
    ///
    /// Each field of `credentials` is `None` for targets that don't require it.
    async fn connect(target: &ConnectTarget, credentials: &Credentials) -> anyhow::Result<Self>;

    /// The sign-in methods the desktop `target` names advertises, read without signing in.
    ///
    /// Reads the protocol's advertisement — the RFB security-type list, the X.224 Connection
    /// Confirm — and disconnects. Never sends a credential.
    async fn inspect(target: &ConnectTarget) -> anyhow::Result<Vec<AdvertisedMethod>>;

    /// Current framebuffer dimensions `(width, height)` in pixels.
    ///
    /// Returns `(0, 0)` until the server sends initial screen dimensions.
    fn framebuffer_dimensions(&self) -> (u32, u32);

    /// Reference to the current RGBA framebuffer (width × height × 4 bytes).
    fn get_rgba_frame(&self) -> &[u8];

    /// Process one pending event from the server.
    ///
    /// Returns `true` if an event was processed, `false` if no events were pending.
    async fn poll_events(&mut self) -> anyhow::Result<bool>;

    /// Request the next framebuffer update from the server.
    ///
    /// `incremental = false` requests a full refresh; `true` requests only changed
    /// regions. Implementations that use a push protocol (e.g. RDP) may treat this
    /// as a no-op.
    async fn request_frame_update(&mut self, incremental: bool) -> anyhow::Result<()>;

    /// Send a pointer (mouse) event to the server.
    ///
    /// `button_mask` follows the RFB convention: bit 0 = left, bit 1 = middle,
    /// bit 2 = right.
    async fn inject_pointer(&mut self, x: u32, y: u32, button_mask: u32) -> anyhow::Result<()>;

    /// Send a keyboard event to the server.
    ///
    /// `keysym` is an X11 keysym value; `pressed` is `true` for key-down.
    async fn inject_key(&mut self, keysym: u32, pressed: bool) -> anyhow::Result<()>;

    /// Scroll over framebuffer point `(x, y)` by `(delta_x, delta_y)` framebuffer pixels, positive
    /// scrolling down and right.
    async fn inject_wheel(
        &mut self,
        x: u32,
        y: u32,
        delta_x: i32,
        delta_y: i32,
    ) -> anyhow::Result<()>;

    /// Cleanly close the connection (best-effort; errors are ignored by the bridge).
    async fn stop(&mut self) -> anyhow::Result<()>;
}

/// Map an ASCII character to its X11 keysym.
///
/// Returns `None` for characters outside the printable ASCII range or without a
/// direct keysym mapping.
pub fn char_to_keysym(c: char) -> Option<u32> {
    match c {
        ' '..='~' => Some(c as u32),
        '\r' | '\n' => Some(0xff0d), // XK_Return
        '\t' => Some(0xff09),        // XK_Tab
        '\x08' => Some(0xff08),      // XK_BackSpace
        '\x1b' => Some(0xff1b),      // XK_Escape
        _ => None,
    }
}

/// Joins the LiveKit room a bridge publishes into; the program's wiring injects it.
#[async_trait::async_trait]
pub trait ServingRooms: Send + Sync {
    /// Join the room `token` grants as one participant that serves `service` over its data channel,
    /// keeps serving it in the background, and returns itself for publishing tracks.
    async fn join_serving(
        &self,
        url: &str,
        token: &str,
        service: Arc<dyn RpcService>,
    ) -> anyhow::Result<LocalParticipant>;
}
