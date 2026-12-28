//! The interface of `tddy-daemon-rpc`: pure port traits, wake configuration values, and service
//! coordinate constants. Holds no logic, no I/O, and no deep-module edges.

use std::path::Path;
use std::time::Duration;

use async_trait::async_trait;
use tonic::transport::Channel;

/// The coordinate the web addresses this service at: `package code_navigation` +
/// `service CodeNavigationService` in `tddy-service-interface/proto/code_navigation.proto`.
pub const CODE_NAVIGATION_SERVICE: &str = "code_navigation.CodeNavigationService";

/// The error a source reports when it cannot hand out a channel; only its `Display` is surfaced.
pub type IndexChannelError = Box<dyn std::error::Error + Send + Sync>;

/// Where the index daemon's channel comes from. The daemon implements it for the registry that
/// manages the index daemon process; `tddy-daemon-rpc` only dials through it.
#[async_trait]
pub trait IndexChannelSource: Send + Sync {
    /// A channel to the index daemon, starting it if nothing has yet.
    async fn connect(&self) -> Result<Channel, IndexChannelError>;

    /// A channel to the index daemon only if it is already running — `None` otherwise. Never starts
    /// it: a passive watcher has no business spawning the process it watches.
    async fn connect_if_running(&self) -> Result<Option<Channel>, IndexChannelError>;

    /// Counts a holder of a channel from [`Self::connect`] as use of the running index daemon, so
    /// it is not stopped for sitting idle while that holder is open. Never starts it.
    async fn keep_alive(&self);

    /// How often a holder of a long-lived channel calls [`Self::keep_alive`] to stay counted as use.
    fn keep_alive_every(&self) -> Duration;
}

/// The host ids on a session's roster (`tddy-host-roster`'s entries, in the daemon).
#[async_trait]
pub trait RosterHostIds: Send + Sync {
    async fn host_ids(&self, session_id: &str) -> Vec<String>;
}

/// How the member-worktree leg reads the free space where the worktrees live, late-bound
/// (`RpcHandlers::attach_worktree_free_space`) so a suite answers a fixed reading instead of the
/// host's `df`.
pub trait WorktreeFreeSpace: Send + Sync {
    /// The free bytes of the filesystem holding `path`; `None` when it cannot be measured.
    fn free_bytes(&self, path: &Path) -> Option<u64>;
}

/// How many cues may wait for the waker before a new one is dropped. A dropped cue loses nothing:
/// the next event, or the gap's timer, looks at the orchestrator again.
pub const WAKE_CUE_CAPACITY: usize = 1_024;

/// How long a wake waits after the event that triggered it, and the least time between two wakes of
/// one orchestrator.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WakeTimings {
    pub settle: Duration,
    pub min_gap: Duration,
}

impl Default for WakeTimings {
    /// 2 s to settle, 30 s between wakes.
    fn default() -> Self {
        Self {
            settle: Duration::from_secs(2),
            min_gap: Duration::from_secs(30),
        }
    }
}

/// One notification's session, handed from the bus to the waker.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WakeCue {
    pub session_id: String,
    pub os_user: String,
    /// The project the cue concerns, when the cue's session is not one this host holds — a record
    /// another host relayed here (n5). `None`: read from the session's own record.
    pub project_id: Option<String>,
}
