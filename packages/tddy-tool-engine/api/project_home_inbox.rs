//! What the two notification tools need from their host, and the page they answer.

use async_trait::async_trait;
use serde::Serialize;
use serde_json::Value;
use tddy_worktree_service_rules::session_target::HomeCaller;

use crate::api::follow::FollowPage;
use crate::api::project_home::ProjectHomePort;

/// One page of either tool's answer: the paging of `#start-parity` 6/9 over the log's records.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct NotificationsPage {
    /// The log's records, as JSON, oldest first.
    #[serde(flatten)]
    pub page: FollowPage<Value>,
    /// How many records the cursor lost to eviction, for a read or a wait; `None` when it lost none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lost: Option<u64>,
    /// A wait's flag: it returned because `timeout_ms` passed, not because a record arrived. `None`
    /// for a read.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub timed_out: Option<bool>,
}

/// What the tools need from the daemon beyond the target resolver: this host's project
/// notification log, scoped to the caller.
#[async_trait]
pub trait ProjectHomeInboxPort: ProjectHomePort {
    /// The records of `home`'s project on this host after `cursor`, for the caller's OS user and
    /// excluding `home`'s own session — with `started_by_me`, only those of sessions whose
    /// orchestrator is `home` (`#orchestrators` 4/11): at most `limit` of them (the default and maximum are the
    /// follow tools'), with `lost` set when `cursor` was evicted. An error names why it could not be
    /// read, among them a `cursor` that no page ever returned.
    ///
    /// The default refuses, so a port that keeps no log (and the fakes of the other home-inbox
    /// nodes' tests) need not name it. The daemon's port reads its log.
    async fn read_notifications(
        &self,
        home: &HomeCaller,
        cursor: &str,
        limit: Option<usize>,
        started_by_me: bool,
    ) -> Result<NotificationsPage, String> {
        let _ = (home, cursor, limit, started_by_me);
        Err(NO_NOTIFICATION_LOG.to_string())
    }

    /// As [`Self::read_notifications`], but holding the call until a record newer than `cursor`
    /// arrives or `timeout_ms` passes. `timeout_ms` is already capped at
    /// [`crate::api::inbox::MAX_WAIT_MS`]; an empty `cursor` waits for the next new record.
    async fn wait_notifications(
        &self,
        home: &HomeCaller,
        cursor: &str,
        timeout_ms: u64,
        started_by_me: bool,
    ) -> Result<NotificationsPage, String> {
        let _ = (home, cursor, timeout_ms, started_by_me);
        Err(NO_NOTIFICATION_LOG.to_string())
    }
}

/// The refusal of a port that keeps no notification log.
pub const NO_NOTIFICATION_LOG: &str = "this host keeps no project notification log";
