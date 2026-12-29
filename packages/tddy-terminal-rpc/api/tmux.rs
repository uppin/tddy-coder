//! A tmux session as a listing reports it.

/// One tmux session on a host's tmux server.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TmuxSession {
    pub name: String,
    /// Windows in the session.
    pub windows: u32,
    /// Clients attached to it.
    pub attached: u32,
}
