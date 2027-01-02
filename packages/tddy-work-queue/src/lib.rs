//! The PR-stack data model's git/GitHub operations.
//!
//! Everything here reads and writes a session's `Changeset.stack` (`tddy-changeset`'s), drives `git`
//! (through `tddy-git`), or talks to the GitHub REST API (through `tddy-github`). None of it is a
//! workflow recipe. The decisions that need the record alone are `tddy-work-queue-rules`'.
//!
//! [`api`] is this crate's interface: the `work_queue.WorkQueueService` handler trait, so the session
//! lifecycle can name it without depending on these operations, and the port to these operations,
//! which [`port::LocalWorkQueueEngine`] implements.

pub use tddy_work_queue_api::api;

pub mod assess;
pub mod chain_health;
pub mod chain_health_reads;
pub mod commit_flow;
pub use tddy_workflow::pr_docs as docs;
pub mod engine;
pub mod git_ops;
pub mod group_rollup;
pub mod inbox_reads;
pub mod item_ops;
pub mod lineage;
pub mod port;
pub mod pr_insight;
pub mod state_sync;
