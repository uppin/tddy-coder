//! The `Tasks` port over a task registry: the trait a caller holds when it spawns, lists and
//! cancels background tasks without knowing the registry that keeps them, the task body trait
//! its bodies implement, and the port's own vocabulary — the list filter, the lifecycle state
//! and the registry events.
//!
//! A contract part: it owns the port traits and the in-memory fake of the port the tests of its
//! callers run against, and holds no behaviour beyond the methods of its own types. The
//! registry that implements the port stays in `tddy-task` itself; the wiring crates build it and
//! pass it as `Arc<dyn Tasks>`.

pub mod mem;
pub mod port;

pub use crate::mem::MemTasks;
pub use crate::port::{TaskBody, TaskFilter, TaskRegistryEvent, TaskState, Tasks, TasksFactory};
