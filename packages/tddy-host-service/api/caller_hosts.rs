//! The hosts this daemon reaches for a signed-in caller, as a port: its SSH-config hosts, its
//! derived hosts, and one derived host resolved by id into what a start is addressed with
//! (`#remote-shell` 11/11). Listing and resolving are the implementation's
//! (`tddy_host_service::service::HostServiceImpl`).
//!
//! PRD: docs/ft/daemon/1-WIP/PRD-2026-11-16-remote-shell-orchestrator-target-start.md

use std::fmt;

use async_trait::async_trait;
use tddy_rpc::Status;
use tddy_service_interface::proto::host::{ListDerivedHostsResponse, ListSshConfigHostsResponse};
use tddy_service_interface::proto::session::SessionTarget;

/// A derived host as a start is addressed at it: the daemon the session starts on, and the target
/// its agent runs on.
#[derive(Debug, Clone, PartialEq)]
pub struct ResolvedDerivedHost {
    /// The parent daemon: `StartSessionRequest.daemon_instance_id`.
    pub parent_instance_id: String,
    /// The host: `StartSessionRequest.target`.
    pub target: SessionTarget,
}

/// Why a derived-host id was not resolved.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DerivedHostResolutionError {
    /// The caller's session token names no signed-in session.
    Unauthenticated,
    /// The hosts could not be listed. Carries the listing's reason.
    Listing(String),
    /// No derived host of the caller's has this id. Carries the ids that were listed, so the agent
    /// is told what it can name.
    Unknown { id: String, listed: Vec<String> },
    /// The host is listed but cannot be used now. Carries the daemon's reason.
    Unusable { id: String, reason: String },
}

impl fmt::Display for DerivedHostResolutionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unauthenticated => f.write_str("invalid or expired session"),
            Self::Listing(reason) => write!(f, "the derived hosts could not be listed: {reason}"),
            Self::Unknown { id, listed } if listed.is_empty() => {
                write!(
                    f,
                    "no derived host is called {id:?}: this host reaches none"
                )
            }
            Self::Unknown { id, listed } => write!(
                f,
                "no derived host is called {id:?}; the hosts reached are: {}",
                listed.join(", ")
            ),
            Self::Unusable { id, reason } => {
                write!(f, "the derived host {id:?} cannot be used now: {reason}")
            }
        }
    }
}

impl std::error::Error for DerivedHostResolutionError {}

/// The hosts this daemon reaches for the caller a session token signs in.
#[async_trait]
pub trait CallerHosts: Send + Sync {
    /// The operator's SSH-config hosts, as `ListSshConfigHosts` answers them on this daemon.
    async fn list_ssh_config_hosts(
        &self,
        session_token: &str,
    ) -> Result<ListSshConfigHostsResponse, Status>;

    /// The derived hosts, as `ListDerivedHosts` answers them on this daemon.
    async fn list_derived_hosts(
        &self,
        session_token: &str,
    ) -> Result<ListDerivedHostsResponse, Status>;

    /// The derived host `id` names: its parent and its target, or why it is not one the caller can
    /// start on.
    async fn resolve_derived_host(
        &self,
        session_token: &str,
        id: &str,
    ) -> Result<ResolvedDerivedHost, DerivedHostResolutionError>;
}
