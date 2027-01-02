//! The port that reads what the goals of a workflow reported.

/// What a refactor goal reported.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RefactorReport {
    pub summary: String,
    pub tasks_completed: u32,
    pub tests_passing: bool,
}

/// Reads what the goals of a workflow reported.
pub trait GoalReports: Send + Sync {
    /// The report in a refactor goal's `output`. `None`: it holds none.
    fn refactor_report(&self, output: &str) -> Option<RefactorReport>;
    /// The summary in an evaluation report. `None`: it holds none.
    fn evaluation_summary(&self, report: &str) -> Option<String>;
}
