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

/// Who asks for a session's tmux listing, and for which session.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TmuxListing<'a> {
    /// The OS user the request's token maps to: whose tmux server a host listing reads.
    pub os_user: &'a str,
    /// The GitHub user the request's token resolves to: whose credentials reach a target.
    pub subject: &'a str,
    /// The session whose "+" menu asks.
    pub session_id: &'a str,
}
