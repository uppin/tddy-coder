//! An attached dashboard window, and what is asked of one.

use tddy_rpc::RequestTransport;
use tddy_service_interface::proto::app_debug::{answer_request_request, WindowRequest};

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
    pub fn to_wire(self) -> tddy_service_interface::proto::app_debug::WindowTarget {
        use tddy_service_interface::proto::app_debug::WindowTarget;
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

/// A window's answer, as the waiting call receives it.
pub type WindowAnswer = answer_request_request::Answer;

/// One request on its way to a window.
#[derive(Debug, Clone, PartialEq)]
pub struct Outgoing {
    /// The admitted call's audit id: a timeout is recorded under it.
    pub audit_id: String,
    pub session_id: String,
    pub window_id: String,
    /// The request's body; the pump mints its `request_id`.
    pub request: WindowRequest,
}

/// One eval an admitted call asks for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EvalCall {
    pub window_id: String,
    pub script: String,
    /// Shown in the prompt.
    pub session_name: String,
}
