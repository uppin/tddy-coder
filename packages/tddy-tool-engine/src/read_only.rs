//! The read-only exec catalog of a project-home session (`#project-home` 4/7).
//!
//! A project-home session may read and search its home worktree but never write, edit, delete or
//! run a process there. The same rule answers both questions the daemon asks — what to advertise
//! and what to execute — so the guarantee never rests on the agent's allowlist alone.
//!
//! Feature doc: docs/ft/daemon/project-concept.md § Project-home session.

use tddy_tool_engine_contract::ToolDef;

/// The exec-catalog tools that only read or search.
const READ_ONLY_TOOLS: [&str; 5] = ["Read", "Grep", "Glob", "ReadLints", "SemanticSearch"];

/// Whether `name` (an exec-catalog tool name, e.g. `Read`) is one a project-home session may run.
pub fn is_read_only_tool(name: &str) -> bool {
    READ_ONLY_TOOLS.contains(&name)
}

/// Whether a project-home session may run `name`: a read-only exec tool, one of the four
/// project-home session tools (`#project-home` 5/7), or one of the seven project-home git tools
/// (`#project-home` 7/7), or one of the eleven stack tools (`#orchestrators` 7/11), whose own role
/// gate is the daemon's. [`is_read_only_tool`] itself is unchanged, so the read-only catalog and
/// every other answer it gives stay as they were.
pub fn is_project_home_allowed_tool(name: &str) -> bool {
    is_read_only_tool(name)
        || crate::project_home_tools::is_project_home_tool(name)
        || crate::project_home_git_tools::is_project_home_git_tool(name)
        || tddy_tool_engine_session_tools::work_queue_tools::is_stack_tool(name)
        || tddy_tool_engine_session_tools::work_item_git_tools::is_stack_git_tool(name)
        || tddy_tool_engine_session_tools::session_message_tools::is_session_message_tool(name)
        || tddy_tool_engine_session_tools::session_file_tools::is_session_file_tool(name)
        || tddy_tool_engine_session_tools::base_freshness_tools::is_base_freshness_tool(name)
        || tddy_tool_engine_session_tools::path_access_tools::is_path_access_tool(name)
        || crate::lsp_root_tools::is_orchestrator_lsp_tool(name)
        || crate::lsp_root_tools::is_lsp_root_tool(name)
        || tddy_tool_engine_session_tools::task_tools::is_task_tool(name)
        || tddy_tool_engine_session_tools::host_tools::is_host_tool(name)
}

/// The prefix `claude` gives a tool served by the `tddy-tools` MCP server.
const MCP_TOOL_PREFIX: &str = "mcp__tddy-tools__";

/// What a project-home session's `claude` is pre-approved to call, in the names `--allowedTools` takes:
/// every tool [`is_project_home_allowed_tool`] lets it run (the read-only tools, the project-home
/// session tools, the project-home git tools and the stack tools), as the `mcp__tddy-tools__*` tools they are reached through. Derived from
/// [`project_home_offered_catalog`](crate::project_home_tools::project_home_offered_catalog), so the
/// set the spawn names, the set the daemon advertises and the set it executes are one set.
pub fn project_home_allowed_tools() -> Vec<String> {
    crate::project_home_tools::project_home_offered_catalog()
        .into_iter()
        .map(|tool| format!("{MCP_TOOL_PREFIX}{}", tool.name))
        .collect()
}

/// The subset of [`crate::tool_catalog`] a project-home session is offered.
pub fn read_only_catalog() -> Vec<ToolDef> {
    crate::tool_catalog()
        .into_iter()
        .filter(|tool| is_read_only_tool(&tool.name))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_read_and_search_tools_are_read_only() {
        // Given every tool the exec catalog offers
        let verdicts: Vec<(String, bool)> = crate::tool_catalog()
            .into_iter()
            .map(|t| {
                let read_only = is_read_only_tool(&t.name);
                (t.name, read_only)
            })
            .collect();

        // Then exactly the reading and searching ones are read-only
        let expected: Vec<(String, bool)> = [
            ("Read", true),
            ("Write", false),
            ("StrReplace", false),
            ("Delete", false),
            ("Grep", true),
            ("Glob", true),
            ("Shell", false),
            ("Await", false),
            ("ReadLints", true),
            ("SemanticSearch", true),
        ]
        .into_iter()
        .map(|(n, r)| (n.to_string(), r))
        .collect();
        assert_eq!(verdicts, expected);
    }

    #[test]
    fn the_project_home_allowed_tools_are_the_read_only_and_project_home_tools_as_mcp_names() {
        // When
        let names = project_home_allowed_tools();

        // Then exactly the read-only tools, the project-home tools, the seven git tools and the
        // eleven stack tools, under their MCP names
        assert_eq!(
            names,
            vec![
                "mcp__tddy-tools__Read",
                "mcp__tddy-tools__Grep",
                "mcp__tddy-tools__Glob",
                "mcp__tddy-tools__ReadLints",
                "mcp__tddy-tools__SemanticSearch",
                "mcp__tddy-tools__ListProjectSessions",
                "mcp__tddy-tools__StartSession",
                "mcp__tddy-tools__GetSessionStart",
                "mcp__tddy-tools__CancelSessionStart",
                "mcp__tddy-tools__ReadSessionWorktree",
                "mcp__tddy-tools__DiffSessionWorktree",
                "mcp__tddy-tools__DescribeSessionStartOptions",
                "mcp__tddy-tools__ListWorktrees",
                "mcp__tddy-tools__GetWorktree",
                "mcp__tddy-tools__ReadSessionActivity",
                "mcp__tddy-tools__ReadSessionTranscript",
                "mcp__tddy-tools__ReadSessionTerminal",
                "mcp__tddy-tools__ClaimSessionTerminal",
                "mcp__tddy-tools__SendSessionKeys",
                "mcp__tddy-tools__ReleaseSessionTerminal",
                "mcp__tddy-tools__AnswerSessionPermission",
                "mcp__tddy-tools__AnswerSessionQuestion",
                "mcp__tddy-tools__WaitProjectNotifications",
                "mcp__tddy-tools__ReadProjectNotifications",
                "mcp__tddy-tools__CreateSessionWatch",
                "mcp__tddy-tools__ListSessionWatches",
                "mcp__tddy-tools__RenewSessionWatch",
                "mcp__tddy-tools__CancelSessionWatch",
                "mcp__tddy-tools__WaitSessionWatchEvents",
                "mcp__tddy-tools__ListSessionWaits",
                "mcp__tddy-tools__StopSessionWait",
                "mcp__tddy-tools__CreateAutomation",
                "mcp__tddy-tools__ListAutomations",
                "mcp__tddy-tools__UpdateAutomation",
                "mcp__tddy-tools__DeleteAutomation",
                "mcp__tddy-tools__ListMetricSeries",
                "mcp__tddy-tools__QueryMetric",
                "mcp__tddy-tools__ListTasks",
                "mcp__tddy-tools__ReadTaskOutput",
                "mcp__tddy-tools__WaitForTask",
                "mcp__tddy-tools__CancelTask",
                "mcp__tddy-tools__GrepTaskOutput",
                "mcp__tddy-tools__ListHosts",
                "mcp__tddy-tools__AddHost",
                "mcp__tddy-tools__RemoveHost",
                "mcp__tddy-tools__StartHost",
                "mcp__tddy-tools__StopHost",
                "mcp__tddy-tools__ScheduleHostShutdown",
                "mcp__tddy-tools__PutHostLaunchScript",
                "mcp__tddy-tools__GetHostLaunchScripts",
                "mcp__tddy-tools__GetHostLaunchScriptExample",
                "mcp__tddy-tools__InstallHostLaunchScripts",
                "mcp__tddy-tools__ProbeHostLaunchScripts",
                "mcp__tddy-tools__PutHostWorktreeLaunchScript",
                "mcp__tddy-tools__GetHostWorktreeLaunchScripts",
                "mcp__tddy-tools__SendSessionMessage",
                "mcp__tddy-tools__ResumeSession",
                "mcp__tddy-tools__SetSessionMark",
                "mcp__tddy-tools__RenameSession",
                "mcp__tddy-tools__DeleteSession",
                "mcp__tddy-tools__ClearWorktree",
                "mcp__tddy-tools__DeleteWorktree",
                "mcp__tddy-tools__RestoreWorktree",
                "mcp__tddy-tools__TerminateSession",
                "mcp__tddy-tools__RefreshWorktreeDiskUsage",
                "mcp__tddy-tools__NotifyOperator",
                "mcp__tddy-tools__CommitSessionWorktree",
                "mcp__tddy-tools__PushSessionBranch",
                "mcp__tddy-tools__RebaseSessionBranch",
                "mcp__tddy-tools__StashSessionWorktree",
                "mcp__tddy-tools__ResetSessionWorktree",
                "mcp__tddy-tools__CheckoutSessionWorktree",
                "mcp__tddy-tools__CleanSessionWorktree",
                "mcp__tddy-tools__work_queue_list",
                "mcp__tddy-tools__work_queue_status",
                "mcp__tddy-tools__work_pr_read",
                "mcp__tddy-tools__work_pr_search",
                "mcp__tddy-tools__work_pr_comments",
                "mcp__tddy-tools__work_item_add",
                "mcp__tddy-tools__work_item_update",
                "mcp__tddy-tools__work_item_delete",
                "mcp__tddy-tools__work_item_set_status",
                "mcp__tddy-tools__work_item_adopt",
                "mcp__tddy-tools__work_item_assign_pr",
                "mcp__tddy-tools__work_item_unassign_pr",
                "mcp__tddy-tools__work_item_link_session",
                "mcp__tddy-tools__work_item_unlink_session",
                "mcp__tddy-tools__work_item_set_labels",
                "mcp__tddy-tools__work_item_set_badge",
                "mcp__tddy-tools__work_item_clear_badge",
                "mcp__tddy-tools__work_queue_set_dependencies",
                "mcp__tddy-tools__work_queue_graph",
                "mcp__tddy-tools__work_queue_waves",
                "mcp__tddy-tools__work_queue_set_limits",
                "mcp__tddy-tools__work_item_inbox",
                "mcp__tddy-tools__work_item_outbox",
                "mcp__tddy-tools__work_item_schedule",
                "mcp__tddy-tools__work_queue_schedule_wave",
                "mcp__tddy-tools__work_item_unschedule",
                "mcp__tddy-tools__work_queue_schedules",
                "mcp__tddy-tools__work_item_attach_file",
                "mcp__tddy-tools__work_item_detach_file",
                "mcp__tddy-tools__work_item_list_files",
                // `#pr-groups` 1/5: the group tools.
                "mcp__tddy-tools__work_group_create",
                "mcp__tddy-tools__work_group_add_member",
                "mcp__tddy-tools__work_group_remove_member",
                "mcp__tddy-tools__work_group_move_member",
                "mcp__tddy-tools__work_group_status",
                "mcp__tddy-tools__work_group_sync_stack",
                "mcp__tddy-tools__work_group_spawn_session",
                "mcp__tddy-tools__work_item_open_pr",
                "mcp__tddy-tools__work_item_ask_operator",
                "mcp__tddy-tools__work_item_withdraw_question",
                "mcp__tddy-tools__work_item_report",
                "mcp__tddy-tools__work_item_merge",
                "mcp__tddy-tools__work_item_close",
                "mcp__tddy-tools__work_item_repoint",
                "mcp__tddy-tools__work_item_set_parents",
                "mcp__tddy-tools__work_item_resolve_conflicts",
                "mcp__tddy-tools__work_item_spawn_session",
                "mcp__tddy-tools__work_item_propagate",
                "mcp__tddy-tools__work_queue_land",
                // Offered to every role (`#activity-wake` 5/5).
                "mcp__tddy-tools__PostSessionMessage",
                "mcp__tddy-tools__ReadSessionMessages",
                // An orchestrator's own files (`#orchestra` 3/9).
                "mcp__tddy-tools__WriteSessionFile",
                "mcp__tddy-tools__ListSessionFiles",
                "mcp__tddy-tools__CheckBaseFreshness",
                "mcp__tddy-tools__RefreshHome",
                "mcp__tddy-tools__RequestPathAccess",
                // An orchestrator's LSP queries and roots (`#orchestra` 8/9).
                "mcp__tddy-tools__LspDiagnostics",
                "mcp__tddy-tools__LspDefinition",
                "mcp__tddy-tools__LspReferences",
                "mcp__tddy-tools__LspHover",
                "mcp__tddy-tools__LspSymbols",
                "mcp__tddy-tools__AddLspRoot",
                "mcp__tddy-tools__RemoveLspRoot",
                "mcp__tddy-tools__ListLspRoots",
            ]
        );
    }

    #[test]
    fn the_read_only_catalog_offers_the_read_only_tools_in_catalog_order() {
        // When
        let names: Vec<String> = read_only_catalog().into_iter().map(|t| t.name).collect();

        // Then
        assert_eq!(
            names,
            vec!["Read", "Grep", "Glob", "ReadLints", "SemanticSearch"]
        );
    }
}
