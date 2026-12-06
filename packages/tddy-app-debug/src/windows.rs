//! The operator's attached dashboard windows.
//!
//! A window's target is **attested by the transport** its attach stream arrived on — HTTP is a
//! browser tab, the in-process IPC bridge is the Tddy Desktop webview — never by what the page
//! says. Every other transport (a LiveKit room, a Unix socket an agent can reach, a pipe) cannot
//! attach a window at all.

use std::collections::HashMap;
use std::pin::Pin;
use std::sync::Mutex;
use std::task::{Context, Poll};

use tddy_rpc::{RequestTransport, Status};
use tddy_service::proto::app_debug::AppDebugFrame;
use tokio::sync::mpsc::UnboundedReceiver;
use tokio_stream::Stream;

use crate::caller::Caller;
use crate::refusal::Refusal;

/// Where a window runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    /// A browser tab, attached over HTTP.
    Browser,
    /// The Tddy Desktop webview, attached over the in-process IPC bridge.
    Desktop,
}

impl Target {
    /// The target a stream arriving over `transport` is, or `None` for a transport that cannot
    /// attach a window.
    #[must_use]
    pub fn attested_by(transport: RequestTransport) -> Option<Self> {
        let _ = transport;
        // TODO(windows): implement
        unimplemented!("TODO(windows): implement Target::attested_by")
    }
}

/// What the page told the daemon about itself. Informational only.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PageDescription {
    pub user_agent: String,
    pub page_path: String,
    pub capabilities: Vec<String>,
}

/// One attached window.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WindowInfo {
    /// Minted by the daemon at attach.
    pub window_id: String,
    pub owner_login: String,
    pub owner_os_user: String,
    pub target: Target,
    pub page: PageDescription,
    pub attached_at_unix_ms: i64,
}

/// The attach stream a page holds: `Availability` frames until it detaches or is detached.
/// Dropping it detaches the window.
pub struct AttachedWindowStream {
    pub(crate) rx: UnboundedReceiver<Result<AppDebugFrame, Status>>,
}

impl Stream for AttachedWindowStream {
    type Item = Result<AppDebugFrame, Status>;

    fn poll_next(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        self.rx.poll_recv(cx)
    }
}

impl Unpin for AttachedWindowStream {}

/// The attached windows of one running daemon.
#[derive(Default)]
pub struct WindowRegistry {
    windows: Mutex<HashMap<String, WindowInfo>>,
}

impl WindowRegistry {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Attach a window for `caller` over `transport`, sending the first `Availability` frame
    /// (`on`). Refuses an agent principal (`permission_denied`) and a transport that is not HTTP or
    /// the in-process bridge (`failed_precondition`).
    pub fn attach(
        &self,
        caller: &Caller,
        transport: RequestTransport,
        page: PageDescription,
        on: bool,
    ) -> Result<(WindowInfo, AttachedWindowStream), Refusal> {
        let _ = (&self.windows, caller, transport, page, on);
        // TODO(windows): implement
        unimplemented!("TODO(windows): implement WindowRegistry::attach")
    }

    /// The windows `os_user` has attached, oldest first. Another user's windows are never listed.
    #[must_use]
    pub fn windows_of(&self, os_user: &str) -> Vec<WindowInfo> {
        let _ = os_user;
        // TODO(windows): implement
        unimplemented!("TODO(windows): implement WindowRegistry::windows_of")
    }

    /// Tell every attached window whether the tools are effectively on.
    pub fn broadcast_availability(&self, on: bool) {
        let _ = on;
        // TODO(windows): implement
        unimplemented!("TODO(windows): implement WindowRegistry::broadcast_availability")
    }

    /// End every attach stream: the tools went effectively off.
    pub fn detach_all(&self) {
        // TODO(windows): implement
        unimplemented!("TODO(windows): implement WindowRegistry::detach_all")
    }
}
