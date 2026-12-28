//! What every RPC handler bumps so a relay daemon does not shut itself down mid-session.
//!
//! The api holds the bump, not the clock: the idle clock the bump lands on is the relay's
//! [`tddy_task_idle::IdleTimeoutTracker`], which the kernel owns (it is re-exported beside the
//! constructor that builds an activity over one), so this value can sit in the interface.

use std::sync::Arc;

/// What every RPC handler bumps so a relay daemon does not shut itself down mid-session: the
/// daemon's idle tracker, when it has one.
///
/// Shared, not copied: `Clone` hands out the same bump, so the session host and every family
/// handler built from it (`tddy-daemon-rpc`) record onto the one clock the relay's idle monitor
/// reads.
#[derive(Clone, Default)]
pub struct RpcActivity {
    record_activity: Option<Arc<dyn Fn() + Send + Sync>>,
}

impl RpcActivity {
    /// Activity recorded by `record` — every [`Self::record`] calls it. The kernel's
    /// `relay_idle::rpc_activity_on` builds one over a relay daemon's idle tracker.
    pub fn recording(record: impl Fn() + Send + Sync + 'static) -> Self {
        Self {
            record_activity: Some(Arc::new(record)),
        }
    }

    /// Record one RPC call, if a clock is attached.
    pub fn record(&self) {
        if let Some(ref record) = self.record_activity {
            record();
        }
    }
}
