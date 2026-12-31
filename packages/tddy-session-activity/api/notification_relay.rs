//! The relay of this host's notification records to the hosts they concern: what it needs from the
//! daemon, and what the daemon asks of a running one. Relaying stays in the implementation's
//! `notification_relay`.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use tddy_session_activity_rules::notification_relay::{FollowRequest, RelayAck, RelayRequest};

/// What the relay needs from the daemon: who this host is, whose sessions are where, and the
/// transport to the other hosts.
#[async_trait]
pub trait RelayPorts: Send + Sync {
    /// This host, as the eligible-daemon roster names it.
    fn local_instance_id(&self) -> String;
    /// This host, by the id that survives this process — what a spawn records as the
    /// orchestrator's host on a daemon that mints its routing id per run. A record naming it
    /// concerns this host, not a peer's.
    fn local_base_instance_id(&self) -> String;
    /// The GitHub login `os_user` maps to on this host.
    fn github_user_of(&self, os_user: &str) -> Option<String>;
    /// Where `os_user`'s sessions live on this host.
    fn sessions_base_for(&self, os_user: &str) -> Option<PathBuf>;
    /// Hand `request` to `host`; its acknowledgement, or why it was not taken.
    async fn relay(&self, host: &str, request: &RelayRequest) -> Result<RelayAck, String>;
    /// Whether `host` is on the roster of live peers right now. A host off it cannot take a
    /// batch, and — past a settle period — is reported to the watches that follow its sessions.
    fn on_roster(&self, host: &str) -> bool;
}

/// A host's relay, as the daemon that started it drives it.
#[async_trait]
pub trait NotificationRelaying: Send + Sync {
    /// Relay until the log is dropped, retrying a host that does not take its batch after `retry`.
    async fn run(self: Arc<Self>, retry: Duration);

    /// Register another host's follow of one of this host's sessions, renewing an earlier one.
    fn follow(&self, request: &FollowRequest);

    /// Whether some live follow asks for the `activity` events of `session_id` of `project_id`.
    fn has_activity_interest(&self, project_id: &str, session_id: &str) -> bool;
}
