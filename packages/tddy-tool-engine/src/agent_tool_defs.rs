//! The value an agent's tool server is given: every definition it registers beside the static catalog.

use tddy_tool_engine_api::api::agent_tools::AgentToolDefs;

use crate::lsp_root_tools::{lsp_root_tool_defs, orchestrator_lsp_tool_defs};
use crate::project_home_git_tools::project_home_git_tool_defs;
use crate::project_home_tools::project_home_tool_defs;
use tddy_tool_engine_session_tools::base_freshness_tools::base_freshness_tool_defs;
use tddy_tool_engine_session_tools::path_access_tools::request_path_access_tool_def;
use tddy_tool_engine_session_tools::session_file_tools::session_file_tool_defs;
use tddy_tool_engine_session_tools::session_message_tools::session_message_tool_defs;
use tddy_tool_engine_session_tools::work_group_session_tools::work_group_session_tool_defs;
use tddy_tool_engine_session_tools::work_item_git_tools::stack_git_tool_defs;
use tddy_tool_engine_session_tools::work_queue_tools::stack_tool_defs;

/// Every definition an agent's tool server registers beside the static catalog.
pub fn agent_tool_defs() -> AgentToolDefs {
    AgentToolDefs {
        work_queue: stack_tool_defs()
            .into_iter()
            .chain(stack_git_tool_defs())
            .collect(),
        // The group-session tools (`#pr-groups` 5/5): the daemon serves the member-worktree tool
        // to a group's own session alone, so it is registered for the dispatch and admitted only
        // when the daemon's answer names it.
        work_group_session: work_group_session_tool_defs(),
        session: project_home_tool_defs()
            .into_iter()
            .chain(project_home_git_tool_defs())
            .chain(session_message_tool_defs())
            .chain(session_file_tool_defs())
            .chain(base_freshness_tool_defs())
            .chain([request_path_access_tool_def()])
            .chain(orchestrator_lsp_tool_defs())
            .chain(lsp_root_tool_defs())
            .collect(),
    }
}
