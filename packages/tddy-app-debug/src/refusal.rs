//! Why the app debug tools refused something. Every refusal is fail-closed and names its reason;
//! the same reason is written to the audit trail.

use tddy_rpc::Status;

/// The class of a refusal, which decides its RPC status code.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RefusalCode {
    /// The caller may not do this: an agent principal on an operator-only call, a session with no
    /// grant, a window of another user.
    PermissionDenied,
    /// The daemon is not in a state that allows it: no eligible project, tools effectively off,
    /// a call forwarded from a peer, a transport that cannot attach a window.
    FailedPrecondition,
    /// The named window or session does not exist.
    NotFound,
    /// The audit trail could not be written, or the daemon's own state could not be read.
    Unavailable,
}

/// A refusal: its class and the reason the caller is told (and the audit records).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refusal {
    pub code: RefusalCode,
    pub reason: String,
}

impl Refusal {
    #[must_use]
    pub fn new(code: RefusalCode, reason: impl Into<String>) -> Self {
        Self {
            code,
            reason: reason.into(),
        }
    }
}

impl From<Refusal> for Status {
    fn from(refusal: Refusal) -> Self {
        match refusal.code {
            RefusalCode::PermissionDenied => Status::permission_denied(refusal.reason),
            RefusalCode::FailedPrecondition => Status::failed_precondition(refusal.reason),
            RefusalCode::NotFound => Status::not_found(refusal.reason),
            RefusalCode::Unavailable => Status::unavailable(refusal.reason),
        }
    }
}
