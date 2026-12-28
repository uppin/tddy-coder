//! The lifecycle status of a task, moved down from the interface: a task's handle holds it and
//! moves it through its transitions, and the interface re-exports it at its old path.

/// Lifecycle status of a task.
///
/// Transitions: `Pending → Running` → one of `Completed | Failed | Cancelled`.
/// A cancel request while `Running` does not flip the status immediately; the body
/// handles its own cleanup, then reports the terminal state.
#[derive(Debug, Clone, PartialEq)]
pub enum TaskStatus {
    Pending,
    Running,
    Completed { exit_code: Option<i32> },
    Failed { message: String },
    Cancelled,
}

impl TaskStatus {
    /// Returns true for any terminal status.
    pub fn is_terminal(&self) -> bool {
        matches!(
            self,
            TaskStatus::Completed { .. } | TaskStatus::Failed { .. } | TaskStatus::Cancelled
        )
    }
}
