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
use crate::refusal::{Refusal, RefusalCode};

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
        match transport {
            RequestTransport::Http => Some(Self::Browser),
            RequestTransport::InProcess => Some(Self::Desktop),
            RequestTransport::LiveKit
            | RequestTransport::UnixSocket
            | RequestTransport::Pipe
            | RequestTransport::Grpc
            | RequestTransport::Direct => None,
        }
    }

    /// The target as the proto spells it.
    #[must_use]
    pub fn to_wire(self) -> tddy_service::proto::app_debug::WindowTarget {
        use tddy_service::proto::app_debug::WindowTarget;
        match self {
            Self::Browser => WindowTarget::Browser,
            Self::Desktop => WindowTarget::Desktop,
        }
    }

    /// The target as the audit record spells it.
    #[must_use]
    pub fn as_audit_str(self) -> &'static str {
        match self {
            Self::Browser => "browser",
            Self::Desktop => "desktop",
        }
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
    /// Each window with the sender its attach stream answers on; dropping the sender ends the
    /// stream, so detaching is dropping the entry.
    windows: Mutex<HashMap<String, (WindowInfo, WindowSender)>>,
}

/// What one attached window's stream answers on.
type WindowSender = tokio::sync::mpsc::UnboundedSender<Result<AppDebugFrame, Status>>;

/// Monotonic suffix for daemon-minted window ids.
fn next_window_serial() -> u64 {
    use std::sync::atomic::{AtomicU64, Ordering};
    static NEXT: AtomicU64 = AtomicU64::new(1);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

fn unix_ms_now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or_default()
}

fn availability_frame(info: &WindowInfo, on: bool) -> AppDebugFrame {
    use tddy_service::proto::app_debug::app_debug_frame::Frame;
    AppDebugFrame {
        frame: Some(Frame::Availability(
            tddy_service::proto::app_debug::Availability {
                window_id: info.window_id.clone(),
                target: info.target.to_wire() as i32,
                on,
            },
        )),
    }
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
        if caller.is_agent() {
            return Err(Refusal::new(
                RefusalCode::PermissionDenied,
                "a session's agent cannot attach a window; only the operator's own signed-in page \
                 may",
            ));
        }
        let Some(target) = Target::attested_by(transport) else {
            return Err(Refusal::new(
                RefusalCode::FailedPrecondition,
                "this transport cannot attach a window; only the dashboard over HTTP or the desktop \
                 webview over its IPC bridge may",
            ));
        };
        let info = WindowInfo {
            window_id: format!("window-{}-{:04}", unix_ms_now(), next_window_serial()),
            owner_login: caller.login.clone(),
            owner_os_user: caller.os_user.clone(),
            target,
            page,
            attached_at_unix_ms: unix_ms_now(),
        };
        let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
        // The first frame carries the availability the page starts with.
        if tx.send(Ok(availability_frame(&info, on))).is_err() {
            return Err(Refusal::new(
                RefusalCode::Unavailable,
                "the attach stream ended before the window could be told its availability",
            ));
        }
        self.windows
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .insert(info.window_id.clone(), (info.clone(), tx));
        Ok((info, AttachedWindowStream { rx }))
    }

    /// The windows `os_user` has attached, oldest first. Another user's windows are never listed.
    #[must_use]
    pub fn windows_of(&self, os_user: &str) -> Vec<WindowInfo> {
        let mut owned: Vec<WindowInfo> = self
            .windows
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .values()
            .map(|(info, _)| info)
            .filter(|info| info.owner_os_user == os_user)
            .cloned()
            .collect();
        owned.sort_by(|a, b| {
            a.attached_at_unix_ms
                .cmp(&b.attached_at_unix_ms)
                .then_with(|| a.window_id.cmp(&b.window_id))
        });
        owned
    }

    /// The attached window named `window_id`, whichever user owns it — so the gate can tell a
    /// window that does not exist from one that belongs to someone else.
    #[must_use]
    pub fn get(&self, window_id: &str) -> Option<WindowInfo> {
        self.windows
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .get(window_id)
            .map(|(info, _)| info.clone())
    }

    /// Tell every attached window whether the tools are effectively on.
    pub fn broadcast_availability(&self, on: bool) {
        let mut windows = self
            .windows
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let detached: Vec<String> = windows
            .iter()
            .filter_map(|(window_id, (info, tx))| {
                if tx.send(Ok(availability_frame(info, on))).is_err() {
                    Some(window_id.clone())
                } else {
                    None
                }
            })
            .collect();
        for window_id in detached {
            windows.remove(&window_id);
        }
    }

    /// End every attach stream: the tools went effectively off.
    pub fn detach_all(&self) {
        self.windows
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::caller::Principal;
    use tokio_stream::StreamExt;

    fn the_operator() -> Caller {
        Caller {
            login: "operator".to_string(),
            os_user: "testdev".to_string(),
            principal: Principal::User,
        }
    }

    #[test]
    fn only_http_and_the_in_process_bridge_attest_a_target() {
        // Given every transport a request can arrive on
        // When each is asked which target it attests
        // Then HTTP is a browser tab, the bridge is the desktop, and nothing else is a window
        assert_eq!(
            [
                RequestTransport::Http,
                RequestTransport::InProcess,
                RequestTransport::LiveKit,
                RequestTransport::UnixSocket,
                RequestTransport::Pipe,
            ]
            .map(Target::attested_by),
            [
                Some(Target::Browser),
                Some(Target::Desktop),
                None,
                None,
                None
            ]
        );
    }

    #[tokio::test]
    async fn detaching_all_windows_ends_every_attach_stream_and_empties_the_listing() {
        // Given two windows of the operator attached
        let registry = WindowRegistry::new();
        let (_, mut first) = registry
            .attach(
                &the_operator(),
                RequestTransport::Http,
                PageDescription::default(),
                true,
            )
            .expect("a browser tab attaches");
        let (_, mut second) = registry
            .attach(
                &the_operator(),
                RequestTransport::InProcess,
                PageDescription::default(),
                true,
            )
            .expect("the desktop webview attaches");
        let _ = (first.next().await, second.next().await);

        // When the tools go effectively off
        registry.detach_all();

        // Then both streams end and no window is listed
        assert!(first.next().await.is_none());
        assert!(second.next().await.is_none());
        assert!(registry.windows_of("testdev").is_empty());
    }
}
