//! The port that lists the exec tools a session is offered.

use std::path::Path;
use std::sync::Arc;

use tddy_fs_contract::Fs;
use tddy_tool_engine_contract::ToolDef;

use crate::api::session_tool_role::SessionToolRole;
use crate::api::start_session_args::StartChoices;

/// The session whose tools are listed.
pub struct OfferedToolsQuery<'a> {
    /// The filesystem the session's records and queues are read through.
    pub fs: &'a Arc<dyn Fs>,
    /// What the session's role entitles its agent to.
    pub role: SessionToolRole,
    /// What `StartSession`'s schema offers.
    pub choices: &'a StartChoices,
    /// Where the queues and the session's records are read. `None`: no work tool is offered.
    pub sessions_base: Option<&'a Path>,
    pub session_id: &'a str,
}

/// Why it cannot be known which tools a session is offered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OfferedToolsUnknown(pub String);

impl std::fmt::Display for OfferedToolsUnknown {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for OfferedToolsUnknown {}

/// Lists the exec tools a session is offered. The program's wiring injects the implementation.
pub trait OfferedTools: Send + Sync {
    /// The tools of `query`'s session.
    fn offered_to(&self, query: OfferedToolsQuery<'_>)
        -> Result<Vec<ToolDef>, OfferedToolsUnknown>;

    /// The tools a project's main is pre-approved to call, by the names its agent knows them by.
    fn project_home_allowed_tools(&self) -> Vec<String>;
}
