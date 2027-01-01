//! What a caller of the work queue needs without the work queue itself: the RPC handler contract of
//! `work_queue.WorkQueueService`, the port [`engine::WorkQueueEngine`] to everything it does with a
//! store, git, GitHub or the inbox, and the values that port speaks.

pub mod chain_health;
pub mod commit_flow;
pub mod engine;
pub mod items;
pub mod landing;
pub mod pull_requests;
pub mod rpc;
pub mod state_sync;
