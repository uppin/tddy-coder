//! Whose vault a session token may open.

use std::sync::Arc;

/// Resolve a `session_token` to the subject whose vault it may open, or `None` when the token names
/// no live session.
///
/// Injected rather than implemented here: verifying a session token is the daemon's job, and doing
/// it in the accounts module would pull in the auth stack it is kept free of. The shape matches the
/// daemon's own session-token resolver, so the daemon can hand that in unchanged.
pub type SessionSubjectResolver = Arc<dyn Fn(&str) -> Option<String> + Send + Sync>;
