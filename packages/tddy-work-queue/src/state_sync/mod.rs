//! The queue's own state (`#queue-truth` 1/12): the store-backed door every daemon source writes an
//! item's signals through ([`StoreStateSync`]), and the first source — the lifecycle of the item's
//! own session ([`QueueLifecycleSync`]).
//!
//! The bus subscriber that feeds [`QueueLifecycleSync`] is the daemon's
//! (`tddy-daemon/src/runtime/queue_state_sync.rs`): it maps a session notification to a
//! [`SessionLifecycle`](tddy_work_queue_rules::item_signals::SessionLifecycle), so this crate takes no
//! dependency on the bus.

mod door;
mod lifecycle;
mod outbox;
mod outbox_format;
mod route;
mod service;

pub use door::StoreStateSync;
pub use lifecycle::QueueLifecycleSync;
pub use outbox::{PendingBatch, SyncOutbox};
pub use route::RoutedStateSync;
pub use service::RemoteSignalsService;
