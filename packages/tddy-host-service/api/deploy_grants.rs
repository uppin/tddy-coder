//! Which sessions may run this host's deployment profiles (`#remote-deploy` 1/8).
//!
//! The host that owns a deployment profile is the authority: it keeps the grants and refuses a run
//! that no grant covers (`#remote-deploy` 5/8). A grant covers exactly one session and one profile.
//! The operator grants one by assigning a profile to a session in the UI; an orchestrator grants one
//! by assigning profiles when it starts a session, after asking the operator in its own session.
//! There is no prompt on this host.
//!
//! Feature: docs/ft/daemon/1-WIP/PRD-2027-01-02-remote-deploy-cross-host-approval.md

use std::io;

/// Who granted a session the use of a profile.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GrantedBy {
    /// The operator, assigning the profile in the UI.
    Operator,
    /// An orchestrator session, assigning the profile when it started the session.
    OrchestratorSession(String),
}

/// What a grant is asked for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GrantRequest {
    /// The operator the grant belongs to, as the GitHub user the caller resolves to.
    pub issued_for: String,
    pub requesting_session_id: String,
    /// The host the requesting session runs on.
    pub requesting_daemon_instance_id: String,
    pub project_id: String,
    /// The profile on this host.
    pub profile_id: String,
    pub granted_by: GrantedBy,
}

/// One session's permission to run one of this host's profiles.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CrossHostGrant {
    pub grant_id: String,
    pub issued_for: String,
    pub requesting_session_id: String,
    pub requesting_daemon_instance_id: String,
    pub project_id: String,
    pub profile_id: String,
    pub granted_by: GrantedBy,
    pub granted_at_unix_ms: i64,
}

/// The deploy-grants port. Deep modules (`#remote-deploy` 4/8 onwards) grant and check through it
/// and never link `tddy-host-service`.
pub trait DeployGrants: Send + Sync {
    /// Grant `request`, persisted before it returns. A session that already holds a grant for the
    /// profile keeps it, and that grant is returned.
    fn grant(&self, request: GrantRequest) -> io::Result<CrossHostGrant>;

    /// The grant that lets `requesting_session_id` on `requesting_daemon_instance_id` run
    /// `profile_id`, if one is held.
    fn covers(
        &self,
        requesting_session_id: &str,
        requesting_daemon_instance_id: &str,
        profile_id: &str,
    ) -> Option<CrossHostGrant>;

    /// Every grant `issued_for` holds on this host.
    fn grants(&self, issued_for: &str) -> Vec<CrossHostGrant>;

    /// Revoke `grant_id` of `issued_for`'s, persisted before it returns. `Ok(false)` when no such
    /// grant was held.
    fn revoke(&self, issued_for: &str, grant_id: &str) -> io::Result<bool>;
}
