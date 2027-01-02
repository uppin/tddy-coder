//! What the watch tools and the watch stream tools need from their host.

use async_trait::async_trait;
use serde_json::Value;
use tddy_tool_engine_contract::WatchStreamRequest;
use tddy_worktree_service_rules::session_target::HomeCaller;

use crate::api::project_home::ProjectHomePort;

/// The refusal of a port that keeps no watches.
pub const NO_SESSION_WATCHES: &str = "this host keeps no session watches";

/// What `CreateSessionWatch` asks for, once its arguments are read.
// `Eq` fell away with the `activity` filter it carries: a `Value` compares by `PartialEq` only.
#[derive(Debug, Clone, PartialEq)]
pub struct WatchRequest {
    pub session_ids: Vec<String>,
    pub started_by_me: bool,
    /// Every kind when the call named none.
    pub kinds: Vec<String>,
    pub ttl_seconds: u64,
    /// Whether an idle orchestrator is sent a turn carrying what the watch matched; off unless the
    /// call sets it.
    pub wake_when_idle: bool,
    /// The `activity` filter the watch narrows its activity events with, as the call named it;
    /// `None` narrows by nothing. The daemon validates it — a `text` that is not a regular
    /// expression refuses the watch.
    pub activity: Option<Value>,
}

/// What the tools need from the daemon: this host's watches, for the caller.
#[async_trait]
pub trait ProjectHomeWatchPort: ProjectHomePort {
    /// A new watch for `home`, answered as the watch's JSON. An error says what to do.
    async fn create_watch(
        &self,
        home: &HomeCaller,
        request: WatchRequest,
    ) -> Result<Value, String> {
        let _ = (home, request);
        Err(NO_SESSION_WATCHES.to_string())
    }

    /// `home`'s live watches, as JSON.
    async fn list_watches(&self, home: &HomeCaller) -> Result<Value, String> {
        let _ = home;
        Err(NO_SESSION_WATCHES.to_string())
    }

    /// `home`'s watch `watch_id` renewed for `ttl_seconds`, as JSON — its wake turned on or off when
    /// `wake_when_idle` is `Some`, kept as it was when `None`.
    async fn renew_watch(
        &self,
        home: &HomeCaller,
        watch_id: &str,
        ttl_seconds: u64,
        wake_when_idle: Option<bool>,
    ) -> Result<Value, String> {
        let _ = (home, watch_id, ttl_seconds, wake_when_idle);
        Err(NO_SESSION_WATCHES.to_string())
    }

    /// End `home`'s watch `watch_id`.
    async fn cancel_watch(&self, home: &HomeCaller, watch_id: &str) -> Result<Value, String> {
        let _ = (home, watch_id);
        Err(NO_SESSION_WATCHES.to_string())
    }
}

/// What the tool needs from the daemon: this host's watches, streamed for the caller.
#[async_trait]
pub trait ProjectHomeWatchStreamPort: ProjectHomePort {
    /// The next batch of `home`'s stream over `request.watch_ids`, held until one is matched or
    /// `request.timeout_ms` passes, answered as `{ stream_id, events, lost, ended, next_ack_seq }`.
    /// An error says what to do.
    async fn wait_watch_events(
        &self,
        home: &HomeCaller,
        request: WatchStreamRequest,
    ) -> Result<Value, String> {
        let _ = (home, request);
        Err(NO_SESSION_WATCHES.to_string())
    }

    /// `home`'s pending waits, answered as `{ waits: [...] }`.
    async fn list_waits(&self, home: &HomeCaller) -> Result<Value, String> {
        let _ = home;
        Err(NO_SESSION_WATCHES.to_string())
    }

    /// Stop `home`'s wait `wait_id`, answered as `{ wait_id, cause, other_wait_ids }`.
    async fn stop_wait(&self, home: &HomeCaller, wait_id: &str) -> Result<Value, String> {
        let _ = (home, wait_id);
        Err(NO_SESSION_WATCHES.to_string())
    }
}
