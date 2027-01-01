//! Where the output and the progress of a running task go.

use crate::progress::ProgressEvent;

/// Sink for routing agent output (e.g. to TUI instead of stderr).
#[derive(Clone)]
pub struct AgentOutputSink(std::sync::Arc<dyn Fn(&str) + Send + Sync>);

impl std::fmt::Debug for AgentOutputSink {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "<agent_output_sink>")
    }
}

/// Sink for routing progress events (ToolUse, TaskStarted, TaskProgress) to TUI.
#[derive(Clone)]
pub struct ProgressSink(std::sync::Arc<dyn Fn(&ProgressEvent) + Send + Sync>);

impl std::fmt::Debug for ProgressSink {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "<progress_sink>")
    }
}

impl ProgressSink {
    /// Create a sink from a closure.
    pub fn new<F>(f: F) -> Self
    where
        F: Fn(&ProgressEvent) + Send + Sync + 'static,
    {
        Self(std::sync::Arc::new(f))
    }

    /// Invoke the sink with the given event.
    pub fn emit(&self, ev: &ProgressEvent) {
        (self.0)(ev);
    }
}

impl AgentOutputSink {
    /// Create a sink from a closure.
    pub fn new<F>(f: F) -> Self
    where
        F: Fn(&str) + Send + Sync + 'static,
    {
        Self(std::sync::Arc::new(f))
    }

    /// Invoke the sink with the given text.
    pub fn emit(&self, s: &str) {
        (self.0)(s);
    }
}

/// The sinks of one task.
#[derive(Clone, Debug, Default)]
pub struct TaskSinks {
    pub agent_output: Option<AgentOutputSink>,
    pub progress: Option<ProgressSink>,
}
