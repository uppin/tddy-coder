//! The interface of `tddy-work-queue`: the handler contract of `work_queue.WorkQueueService` and
//! the port to the queue's engine.
//!
//! This file is the crate root of the `tddy_work_queue_api` crate: `mod.rs` beside it holds the
//! interface, and the implementation re-exports the crate.

#[path = "mod.rs"]
pub mod api;
