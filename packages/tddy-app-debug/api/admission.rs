//! Who calls, what the operator granted, one call as the gate sees it, and what an admitted call
//! carries.

/// Whose authority a token carries.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Principal {
    /// The operator's own token, as a signed-in dashboard holds it.
    User,
    /// A session's agent: the token was minted for `session_id`.
    Agent { session_id: String },
}

/// A resolved caller.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Caller {
    pub login: String,
    pub os_user: String,
    pub principal: Principal,
}

impl Caller {
    /// True for a token carrying the agent principal.
    #[must_use]
    pub fn is_agent(&self) -> bool {
        matches!(self.principal, Principal::Agent { .. })
    }

    /// `agent` or `user` — how the audit record names the principal.
    #[must_use]
    pub fn principal_as_str(&self) -> &'static str {
        match self.principal {
            Principal::User => "user",
            Principal::Agent { .. } => "agent",
        }
    }
}

/// One session the operator switched on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Grant {
    pub session_id: String,
    /// The project the session belonged to at grant time, as the daemon saw it — the gate reads the
    /// project from here, never from the session's own `.session.yaml`.
    pub project_id: String,
    pub granted_by: String,
    pub granted_at_unix_ms: i64,
}

/// One tool call as the gate sees it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolCall {
    pub session_token: String,
    pub session_id: String,
    pub tool: String,
    pub args_json: String,
    /// The `daemon_instance_id` the call names; empty or this daemon's own id means "here".
    pub daemon_instance_id: String,
    /// This daemon's own instance id, to compare `daemon_instance_id` against.
    pub local_daemon_instance_id: String,
    /// The window the call addresses, when it addresses one.
    pub window_id: Option<String>,
}

/// An admitted call: who made it, under which grant, and the audit id its outcome is recorded
/// under.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Admitted {
    pub caller: Caller,
    pub grant: Grant,
    pub audit_id: String,
}
