//! The operator approves an action a session on another host sets up on this one
//! (`#remote-deploy` 1/9).
//!
//! The host whose resources an action touches is the authority: it raises the approval prompt, holds
//! the grant, and enforces it. A caller names what it asks for as opaque, human-readable strings plus
//! a stable [`ApprovalRequest::grant_key`]; what a deployment asks for is `#remote-deploy` 4/9's to
//! decide. Same-host actions never reach this port: callers call it for cross-host actions only.
//!
//! Feature: docs/ft/daemon/1-WIP/PRD-2027-01-02-remote-deploy-cross-host-approval.md

/// How far an approval reaches.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GrantScope {
    /// The requesting session only, until it ends.
    Session,
    /// Every session of the requesting project on the requesting host.
    Project,
    /// As [`GrantScope::Project`], kept until the operator revokes it.
    UntilRevoked,
}

/// What a session on another host asks to set up here.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApprovalRequest {
    /// The operator asked, as the GitHub user the requesting session resolves to.
    pub issued_for: String,
    pub requesting_session_id: String,
    pub requesting_daemon_instance_id: String,
    /// The requesting host's display name, for the prompt's subject.
    pub requesting_host_label: String,
    pub project_id: String,
    /// What the action is keyed on (e.g. a deployment profile id). A grant covers requests with the
    /// same key, within its scope.
    pub grant_key: String,
    /// Human-readable: what is set up. **Never a secret.**
    pub action: String,
    /// Human-readable: on what. **Never a secret.**
    pub target: String,
}

/// One approval the operator gave.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CrossHostGrant {
    pub grant_id: String,
    pub issued_for: String,
    pub grant_key: String,
    pub requesting_session_id: String,
    pub requesting_daemon_instance_id: String,
    pub project_id: String,
    pub action: String,
    pub target: String,
    pub scope: GrantScope,
    pub granted_at_unix_ms: i64,
}

/// How a request for approval ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ApprovalOutcome {
    /// A grant covers the request — an existing one, or the one the operator just gave.
    Approved(CrossHostGrant),
    /// The operator turned it down. No grant is recorded.
    Declined,
    /// Nobody answered before the prompt expired. No grant is recorded.
    Expired,
}

/// The cross-host approval port. Deep modules (`#remote-deploy` 4/9 onwards) ask through it and
/// never link `tddy-host-service`.
#[async_trait::async_trait]
pub trait CrossHostApproval: Send + Sync {
    /// The grant covering `request`, or — when none does — the outcome of one prompt raised to its
    /// operator.
    async fn require(&self, request: ApprovalRequest) -> ApprovalOutcome;

    /// Every grant `issued_for` holds on this host.
    fn grants(&self, issued_for: &str) -> Vec<CrossHostGrant>;

    /// Revoke `grant_id` of `issued_for`'s. `false` when no such grant was held.
    fn revoke(&self, issued_for: &str, grant_id: &str) -> bool;
}
