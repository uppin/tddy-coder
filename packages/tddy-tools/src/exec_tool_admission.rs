//! Which exec tools a session's agent is advertised (`#project-home` 5/7).
//!
//! The exec catalog is merged into the tool router once, at construction, so every tool the daemon can
//! run is callable by name. What `tools/list` reports is filtered per call: a tool in the exec catalog
//! is advertised only when the daemon admits it for this session. A tool outside the exec catalog is
//! not this module's concern and is always advertised.
//!
//! The daemon's answer is the single source. It is the set `ListExecTools` returns for the session, and
//! for a project-home session that is its read-only tools and the project-home tools.
//!
//! A failed ask is a refusal: `tools/list` returns an error that names the failure, and no exec tool is
//! offered. There is no catalog of this crate's own to fall back to.
//!
//! Every transport asks: the daemon's HTTP relay and unix socket, the sandbox socket (the runner relays
//! the question to the host daemon) and LiveKit (the remote daemon's `ExecToolService`). With no transport
//! configured there is no daemon to ask, and no exec tool is registered to admit.

use std::collections::HashSet;
use std::sync::LazyLock;

use tddy_session_tool_client::SessionExecToolAnswer;
use tddy_tool_engine::base_freshness_tools::base_freshness_tool_defs;
use tddy_tool_engine::lsp_root_tools::{
    is_orchestrator_lsp_tool, lsp_root_tool_defs, orchestrator_lsp_tool_defs,
};
use tddy_tool_engine::path_access_tools::request_path_access_tool_def;
use tddy_tool_engine::project_home_git_tools::project_home_git_tool_defs;
use tddy_tool_engine::project_home_tools::project_home_tool_defs;
use tddy_tool_engine::session_file_tools::session_file_tool_defs;
use tddy_tool_engine::session_message_tools::session_message_tool_defs;
use tddy_tool_engine::work_item_git_tools::stack_git_tool_defs;
use tddy_tool_engine::work_queue_tools::stack_tool_defs;

use crate::mcp_primitives::RemoteToolDef;

/// The exec tool names of the static catalog: the daemon-wide set an unscoped caller is given.
pub fn static_exec_tool_names() -> Vec<String> {
    tddy_tool_engine::tool_catalog()
        .into_iter()
        .map(|tool| tool.name)
        .collect()
}

/// The exec tool names this session may be offered, from the daemon's answer.
///
/// `Err` carries the reason the exec tools are refused. The caller surfaces it; this does not offer
/// anything in its place.
pub fn admission_from_answer(answer: SessionExecToolAnswer) -> Result<Vec<String>, String> {
    match answer {
        SessionExecToolAnswer::Admitted(names) => Ok(names),
        SessionExecToolAnswer::Failed(reason) => Err(format!(
            "tddy-tools cannot list this session's exec tools: {reason}. No exec tool is offered until \
             the daemon answers."
        )),
        // Nothing is configured to ask, and no exec tool is registered, so there is nothing to admit.
        SessionExecToolAnswer::NoTransport => Ok(Vec::new()),
    }
}

/// The exec tool names this session may be offered, asked of the daemon now (see [`admission_from_answer`]).
pub async fn admitted_exec_tool_names() -> Result<Vec<String>, String> {
    admission_from_answer(crate::session_tool_client::session_exec_tool_answer().await)
}

/// The project-home tools, the project-home git tools (`#project-home` 7/7) and the stack tools
/// (`#orchestrators` 7/11), and the session message tools every role is offered (`#activity-wake`
/// 5/5), as MCP tool definitions. Registered at construction so a call to one of them dispatches;
/// advertised only to a session the daemon admits them for.
pub fn project_home_remote_tool_defs() -> Vec<RemoteToolDef> {
    project_home_tool_defs()
        .into_iter()
        .chain(project_home_git_tool_defs())
        .chain(stack_tool_defs())
        .chain(stack_git_tool_defs())
        // The group-session tools (`#pr-groups` 5/5): the daemon serves the member-worktree tool
        // to a group's own session alone, so it is registered for the dispatch and admitted only
        // when the daemon's answer names it.
        .chain(tddy_tool_engine::work_group_session_tools::work_group_session_tool_defs())
        .chain(session_message_tool_defs())
        .chain(session_file_tool_defs())
        .chain(base_freshness_tool_defs())
        .chain([request_path_access_tool_def()])
        .chain(orchestrator_lsp_tool_defs())
        .chain(lsp_root_tool_defs())
        .map(|tool| RemoteToolDef {
            name: tool.name,
            description: tool.description,
            input_schema_json: tool.input_schema_json,
        })
        .collect()
}

/// The eleven stack plan tools and six stack git tools alone, as MCP tool definitions: the
/// daemon's exec tools that used to be this crate's `pr_*` methods.
pub fn stack_remote_tool_defs() -> Vec<RemoteToolDef> {
    stack_tool_defs()
        .into_iter()
        .chain(stack_git_tool_defs())
        .map(|tool| RemoteToolDef {
            name: tool.name,
            description: tool.description,
            input_schema_json: tool.input_schema_json,
        })
        .collect()
}

/// Every name in the exec catalog: the static catalog, the project-home tools, the project-home git
/// tools and the stack tools. Built once, since `tools/list` asks it for every tool of every listing.
static EXEC_CATALOG_NAMES: LazyLock<HashSet<String>> = LazyLock::new(|| {
    static_exec_tool_names()
        .into_iter()
        .chain(
            project_home_remote_tool_defs()
                .into_iter()
                .map(|tool| tool.name),
        )
        .collect()
});

/// Whether the tool `name` is advertised, given the exec tool names the daemon admits.
pub fn is_advertised(name: &str, admitted: &[String]) -> bool {
    // The `Lsp*` tools are also an ordinary session's when its owner signalled a language server
    // (`TDDY_LSP_TOOLS`); an orchestrator is offered them by the daemon's admission instead.
    if is_orchestrator_lsp_tool(name) && tddy_lsp_executor_api::api::lsp_tools::lsp_tools_enabled()
    {
        return true;
    }
    !EXEC_CATALOG_NAMES.contains(name) || admitted.iter().any(|admitted| admitted == name)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tddy_tool_engine::project_home_tools::project_home_offered_catalog;

    fn advertised_exec_names(admitted: &[String]) -> Vec<String> {
        let mut names: Vec<String> = EXEC_CATALOG_NAMES
            .iter()
            .filter(|name| is_advertised(name, admitted))
            .cloned()
            .collect();
        names.sort();
        names
    }

    fn sorted(names: &[&str]) -> Vec<String> {
        let mut names: Vec<String> = names.iter().map(|name| name.to_string()).collect();
        names.sort();
        names
    }

    #[test]
    fn a_project_home_session_is_advertised_its_read_only_tools_and_the_project_home_tools() {
        // Given the answer the daemon gives a project-home session
        let admitted: Vec<String> = project_home_offered_catalog()
            .into_iter()
            .map(|tool| tool.name)
            .collect();

        // When the advertised exec tools are read
        let advertised = advertised_exec_names(&admitted);

        // Then exactly the read-only tools, the project-home tools (the four session watch
        // tools and the two wait tools among them, plus the seven host launch script tools),
        // the seven git tools, the eleven stack plan tools and the six stack git tools,
        // and no write or shell tool
        assert_eq!(
            advertised,
            sorted(&[
                "Read",
                "Grep",
                "Glob",
                "ReadLints",
                "SemanticSearch",
                "ListProjectSessions",
                "StartSession",
                "GetSessionStart",
                "CancelSessionStart",
                "DescribeSessionStartOptions",
                "ReadSessionWorktree",
                "DiffSessionWorktree",
                "ListWorktrees",
                "GetWorktree",
                "ReadSessionActivity",
                "ReadSessionTranscript",
                "ReadSessionTerminal",
                "ClaimSessionTerminal",
                "SendSessionKeys",
                "ReleaseSessionTerminal",
                "AnswerSessionPermission",
                "AnswerSessionQuestion",
                "WaitProjectNotifications",
                "ReadProjectNotifications",
                "CreateSessionWatch",
                "ListSessionWaits",
                "ListSessionWatches",
                "RenewSessionWatch",
                "CancelSessionWatch",
                "WaitSessionWatchEvents",
                "CreateAutomation",
                "ListAutomations",
                "UpdateAutomation",
                "DeleteAutomation",
                "ListMetricSeries",
                "QueryMetric",
                "ListTasks",
                "ReadTaskOutput",
                "WaitForTask",
                "CancelTask",
                "GrepTaskOutput",
                "ListHosts",
                "AddHost",
                "RemoveHost",
                "StartHost",
                "StopHost",
                "ScheduleHostShutdown",
                "PutHostLaunchScript",
                "GetHostLaunchScripts",
                "GetHostLaunchScriptExample",
                "InstallHostLaunchScripts",
                "ProbeHostLaunchScripts",
                "PutHostWorktreeLaunchScript",
                "GetHostWorktreeLaunchScripts",
                "SendSessionMessage",
                "ResumeSession",
                "SetSessionMark",
                "StopSessionWait",
                "RenameSession",
                "DeleteSession",
                "ClearWorktree",
                "DeleteWorktree",
                "RestoreWorktree",
                "TerminateSession",
                "CommitSessionWorktree",
                "PushSessionBranch",
                "RebaseSessionBranch",
                "StashSessionWorktree",
                "ResetSessionWorktree",
                "CheckoutSessionWorktree",
                "CleanSessionWorktree",
                "RefreshWorktreeDiskUsage",
                "NotifyOperator",
                "work_queue_list",
                "work_queue_status",
                "work_pr_read",
                "work_pr_search",
                "work_pr_comments",
                "work_item_add",
                "work_item_update",
                "work_item_delete",
                "work_item_set_status",
                "work_item_adopt",
                "work_item_assign_pr",
                "work_item_unassign_pr",
                "work_item_link_session",
                "work_item_unlink_session",
                "work_item_set_labels",
                "work_item_set_badge",
                "work_item_clear_badge",
                "work_queue_set_dependencies",
                "work_queue_graph",
                "work_queue_waves",
                "work_item_inbox",
                "work_item_outbox",
                "work_item_schedule",
                "work_queue_schedule_wave",
                "work_item_unschedule",
                "work_queue_schedules",
                "work_item_merge",
                "work_item_close",
                "work_item_repoint",
                "work_item_set_parents",
                "work_item_resolve_conflicts",
                "work_item_spawn_session",
                "work_item_attach_file",
                "work_item_detach_file",
                "work_item_list_files",
                "work_group_create",
                "work_group_add_member",
                "work_group_remove_member",
                "work_group_move_member",
                "work_group_status",
                "work_group_sync_stack",
                "work_group_spawn_session",
                "work_item_propagate",
                "work_queue_land",
                "PostSessionMessage",
                "ReadSessionMessages",
                "WriteSessionFile",
                "ListSessionFiles",
                "CheckBaseFreshness",
                "RefreshHome",
                "RequestPathAccess",
                "LspDiagnostics",
                "LspDefinition",
                "LspReferences",
                "LspHover",
                "LspSymbols",
                "AddLspRoot",
                "RemoveLspRoot",
                "ListLspRoots",
            ])
        );
    }

    #[test]
    fn an_ordinary_session_is_advertised_the_exec_catalog_without_the_project_home_tools() {
        // Given the answer the daemon gives an ordinary session: the catalog, no project-home tools
        let admitted = static_exec_tool_names();

        // When the advertised exec tools are read
        let advertised = advertised_exec_names(&admitted);

        // Then every catalog tool and none of the project-home tools
        assert_eq!(
            advertised,
            sorted(
                &static_exec_tool_names()
                    .iter()
                    .map(String::as_str)
                    .collect::<Vec<_>>()
            )
        );
        assert!(!advertised.iter().any(|name| name == "ListProjectSessions"));
        assert!(!advertised.iter().any(|name| name == "DiffSessionWorktree"));
        assert!(!advertised
            .iter()
            .any(|name| name == "CommitSessionWorktree"));
    }

    #[test]
    fn a_failed_ask_refuses_the_exec_tools_and_names_the_failure() {
        // Given the daemon was asked and did not answer usefully
        let answer =
            SessionExecToolAnswer::Failed("ListExecTools did not answer within 10s".into());

        // When the admission is read
        let admission = admission_from_answer(answer);

        // Then it is a refusal naming the failure, and nothing is offered in its place
        let reason = admission.expect_err("a failed ask refuses the exec tools");
        assert!(reason.contains("did not answer within 10s"), "{reason}");
        assert!(reason.contains("No exec tool is offered"), "{reason}");
    }

    #[test]
    fn an_admitted_answer_is_advertised_exactly_as_the_daemon_gave_it() {
        // Given the daemon's answer for a project-home session
        let names: Vec<String> = project_home_offered_catalog()
            .into_iter()
            .map(|tool| tool.name)
            .collect();

        // When the admission is read
        let admitted = admission_from_answer(SessionExecToolAnswer::Admitted(names.clone()))
            .expect("an admitted answer is not refused");

        // Then the advertised set is that answer
        assert_eq!(admitted, names);
        assert!(!is_advertised("ReadSessionWorktree", &[]));
        assert!(is_advertised("ReadSessionWorktree", &admitted));
    }

    #[test]
    fn no_configured_transport_admits_nothing_and_is_not_a_refusal() {
        // Given no session-tool transport: no exec tool is registered, so there is nothing to admit
        let admitted = admission_from_answer(SessionExecToolAnswer::NoTransport)
            .expect("no transport is not a failed ask");

        // Then nothing is admitted, and a tool outside the exec catalog is still advertised
        assert_eq!(admitted, Vec::<String>::new());
        assert!(is_advertised("approval_prompt", &admitted));
        assert!(!is_advertised("Write", &admitted));
    }

    #[test]
    fn a_tool_outside_the_exec_catalog_is_advertised_whatever_the_answer() {
        // Given an answer that admits nothing
        let admitted: Vec<String> = Vec::new();

        // When a tool that is not an exec tool is checked
        // Then it is advertised: this module only shapes the exec catalog
        assert!(is_advertised("approval_prompt", &admitted));
    }
}
