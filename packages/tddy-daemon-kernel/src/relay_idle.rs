//! Idle-timeout tracker for relay daemon mode.
//!
//! The implementation now lives in the library part `tddy-task-idle`
//! ([`tddy_task_idle::IdleTimeoutTracker`]) so it can be shared with other long-running
//! subsystems (e.g. the reusable-LSP registry). This re-export keeps the historical
//! `crate::relay_idle::IdleTimeoutTracker` path stable.

use std::sync::Arc;

pub use tddy_daemon_kernel_api::api::RpcActivity;
pub use tddy_task_idle::IdleTimeoutTracker;

/// Activity recorded onto `tracker`: the [`RpcActivity`] every RPC handler bumps so a relay
/// daemon does not shut itself down mid-session. The bump and the clock are separate values —
/// the clock is this crate's, the bump the interface's — so a service that only records needs
/// no dependency on the tracker.
pub fn rpc_activity_on(tracker: Arc<IdleTimeoutTracker>) -> RpcActivity {
    RpcActivity::recording(move || tracker.record_activity())
}
