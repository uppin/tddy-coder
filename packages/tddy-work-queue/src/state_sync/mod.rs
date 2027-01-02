//! The queue's own state (`#queue-truth` 1/12): the store-backed door every daemon source writes an
//! item's signals through ([`StoreStateSync`]), and the first source — the lifecycle of the item's
//! own session ([`QueueLifecycleSync`]).
//!
//! The bus subscriber that feeds [`QueueLifecycleSync`] is the daemon's
//! (`tddy-daemon/src/runtime/queue_state_sync.rs`): it maps a session notification to a
//! [`SessionLifecycle`](tddy_work_queue_rules::item_signals::SessionLifecycle), so this crate takes no
//! dependency on the bus.

mod decisions;
mod door;
mod host_decisions;
mod lifecycle;
mod limits;
mod outbox;
mod outbox_format;
mod pr_source;
mod report;
mod route;
mod routed_item_door;
mod routed_lifecycle;
mod service;
mod session_keyed;
mod target;
mod trunk_source;
mod worktree_source;

pub use decisions::{OperatorDecisions, OPERATOR_DECISIONS_SOURCE};
pub use door::StoreStateSync;
pub use host_decisions::HostOperatorDecisions;
pub use lifecycle::QueueLifecycleSync;
pub use limits::{HoldsRefreshedAfterLifecycle, ReadinessHoldsSync, READINESS_HOLDS_SOURCE};
pub use outbox::{PendingBatch, SyncOutbox};
pub use pr_source::{QueuePrSync, PR_STATE_SOURCE};
pub use report::{HostSessionReports, RoutedDoors, SessionReports, SESSION_REPORT_SOURCE_PREFIX};
pub use route::RoutedStateSync;
pub use routed_item_door::RoutedItemDoor;
pub use routed_lifecycle::RoutedLifecycleSync;
pub use service::RemoteSignalsService;
pub use session_keyed::SessionKeyedDoor;
pub use target::{TargetStateParts, TargetStateReconciler, TARGET_STATE_SOURCE};
/// The delay before the delivery loop's `attempt`th retry, for the daemon that drives the loop.
pub use tddy_work_queue_rules::sync_retry::retry_delay;
pub use trunk_source::{QueueTrunkSync, TRUNK_BEHIND_KEY, TRUNK_SOURCE};
pub use worktree_source::{
    AliveSessions, QueueWorktreeSync, WorktreeRefreshedAfterLifecycle, WORKTREE_SOURCE,
};
