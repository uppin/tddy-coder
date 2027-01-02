use super::session_type::DeclaredSessionType;
use super::CodingAgentSpec;

/// The coding agents a host declares, as the code that reads their specs sees them.
pub trait CodingAgents: Send + Sync {
    /// Every agent, ordered by id.
    fn all(&self) -> Vec<&CodingAgentSpec>;
    fn get(&self, id: &str) -> Option<&CodingAgentSpec>;
    /// The agent a session of `session_type` runs.
    fn for_session_type(&self, session_type: &str) -> Option<&CodingAgentSpec>;
    /// The session type agent `id` declares, when it declares one.
    fn session_type_of(&self, id: &str) -> Option<&str>;
    /// Every declared session type, ordered by its name.
    fn session_types(&self) -> Vec<&DeclaredSessionType>;
}

/// No agents: every lookup is `None`, every gate refuses.
#[derive(Debug, Clone, Copy, Default)]
pub struct NoCodingAgents;

impl CodingAgents for NoCodingAgents {
    fn all(&self) -> Vec<&CodingAgentSpec> {
        Vec::new()
    }

    fn get(&self, _id: &str) -> Option<&CodingAgentSpec> {
        None
    }

    fn for_session_type(&self, _session_type: &str) -> Option<&CodingAgentSpec> {
        None
    }

    fn session_type_of(&self, _id: &str) -> Option<&str> {
        None
    }

    fn session_types(&self) -> Vec<&DeclaredSessionType> {
        Vec::new()
    }
}
