//! The interface of `tddy-task`: the `Tasks` port over the task registry, and the task values
//! that outlive the registry that runs them.
//!
//! A crate that only reports or waits on a task — a spawn backend reporting its child's exit, a
//! session action reading a task's terminal status, an LSP host spawning language servers —
//! depends on this interface rather than on the registry that spawns, tracks and cancels tasks.
//! The registry itself (`TaskRegistry` in `tddy-task`) keeps state and stays in the
//! implementation, which depends on this interface and re-exports it.
//!
//! The port's traits and the in-memory fake of the port live in the contract part
//! (`tddy-task-contract`), and the stateful handle types in the library part
//! (`tddy-task-handle`) — a library may not depend on an interface, and a contract owns the
//! trait its fake implements — so this interface re-exports both at their old paths.
//!
//! The one port of its own is [`LoggedProcesses`]: a task body that runs a program does I/O, so
//! a caller that holds no implementation is handed one.

pub mod logged_process;

pub use crate::api::logged_process::{LoggedProcess, LoggedProcesses};
pub use tddy_task_contract::{
    TaskBody, TaskFilter, TaskRegistryEvent, TaskState, Tasks, TasksFactory,
};
pub use tddy_task_handle::{
    exit_channel, ChannelKind, ChildExit, ExitReceiver, ExitSender, HolderGone, Retention,
    TaskChannel, TaskContext, TaskHandle, TaskId, TaskLabels, TaskLog, TaskSpec, TaskStatus,
    LABEL_HOST,
};
