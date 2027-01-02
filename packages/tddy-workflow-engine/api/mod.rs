//! The workflow engine's interface: the recipe it runs, and the ports that build and run engines.

pub mod engines;
pub mod goal_tasks;
pub mod recipe;

pub use engines::{
    AgentOrchestration, AgentOrchestrationStart, WorkflowEngines, WorkflowRunError, WorkflowRuns,
};
pub use goal_tasks::GoalTasks;
pub use recipe::{WorkflowEventSender, WorkflowRecipe};
