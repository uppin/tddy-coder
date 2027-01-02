//! The rules over tool names alone: which family a name is of, and which sessions may call it.

use crate::tool_names::*;

/// Whether `name` is one of the project-home tools.
pub fn is_project_home_tool(name: &str) -> bool {
    matches!(
        name,
        LIST_PROJECT_SESSIONS
            | START_SESSION
            | GET_SESSION_START
            | CANCEL_SESSION_START
            | DESCRIBE_SESSION_START_OPTIONS
            | READ_SESSION_WORKTREE
            | DIFF_SESSION_WORKTREE
            | LIST_WORKTREES
            | GET_WORKTREE
            | READ_SESSION_ACTIVITY
            | READ_SESSION_TRANSCRIPT
            | TERMINATE_SESSION
            | REFRESH_WORKTREE_DISK_USAGE
            | READ_SESSION_TERMINAL
            | CLAIM_SESSION_TERMINAL
            | SEND_SESSION_KEYS
            | RELEASE_SESSION_TERMINAL
            | ANSWER_SESSION_PERMISSION
            | ANSWER_SESSION_QUESTION
            | WAIT_PROJECT_NOTIFICATIONS
            | READ_PROJECT_NOTIFICATIONS
            | NOTIFY_OPERATOR
            | SEND_SESSION_MESSAGE
            | RESUME_SESSION
            | SET_SESSION_MARK
            | RENAME_SESSION
            | DELETE_SESSION
            | CLEAR_WORKTREE
            | DELETE_WORKTREE
            | RESTORE_WORKTREE
            | CREATE_SESSION_WATCH
            | LIST_SESSION_WATCHES
            | RENEW_SESSION_WATCH
            | CANCEL_SESSION_WATCH
            | WAIT_SESSION_WATCH_EVENTS
            | CREATE_AUTOMATION
            | LIST_AUTOMATIONS
            | UPDATE_AUTOMATION
            | DELETE_AUTOMATION
            | LIST_METRIC_SERIES
            | QUERY_METRIC
    )
}

/// Whether `name` is a project-home tool that acts on a host, and so takes
/// [`TARGET_DAEMON_INSTANCE_ID`](crate::target_host::TARGET_DAEMON_INSTANCE_ID): read, diff, the two worktree tools, the seven git tools, the
/// terminal tools (`#home-inbox` 2/8, 5/8), `DescribeSessionStartOptions`, which describes the host
/// it names (`#start-parity` 5/9), and the two notification tools, which read the host they name
/// (`#home-inbox` 7/8).
pub fn is_project_home_target_tool(name: &str) -> bool {
    matches!(
        name,
        READ_SESSION_WORKTREE
            | DIFF_SESSION_WORKTREE
            | LIST_WORKTREES
            | GET_WORKTREE
            | DESCRIBE_SESSION_START_OPTIONS
            | READ_SESSION_ACTIVITY
            | READ_SESSION_TRANSCRIPT
            | TERMINATE_SESSION
            | REFRESH_WORKTREE_DISK_USAGE
            | READ_SESSION_TERMINAL
            | CLAIM_SESSION_TERMINAL
            | SEND_SESSION_KEYS
            | RELEASE_SESSION_TERMINAL
            | ANSWER_SESSION_PERMISSION
            | ANSWER_SESSION_QUESTION
            | WAIT_PROJECT_NOTIFICATIONS
            | READ_PROJECT_NOTIFICATIONS
            | SEND_SESSION_MESSAGE
            | RESUME_SESSION
            | SET_SESSION_MARK
            | RENAME_SESSION
            | DELETE_SESSION
            | CLEAR_WORKTREE
            | DELETE_WORKTREE
            | RESTORE_WORKTREE
    ) || is_project_home_git_tool(name)
}

/// Whether `name` acts on a session's checkout: read, diff, restore and the git tools. Named with a
/// split session's agent half — which has no checkout — such a tool acts on its codebase half.
pub fn is_worktree_target_tool(name: &str) -> bool {
    matches!(
        name,
        READ_SESSION_WORKTREE | DIFF_SESSION_WORKTREE | RESTORE_WORKTREE
    ) || is_project_home_git_tool(name)
}

/// Whether `name` is one of the seven project-home git tools.
pub fn is_project_home_git_tool(name: &str) -> bool {
    matches!(
        name,
        COMMIT_SESSION_WORKTREE
            | PUSH_SESSION_BRANCH
            | REBASE_SESSION_BRANCH
            | STASH_SESSION_WORKTREE
            | RESET_SESSION_WORKTREE
            | CHECKOUT_SESSION_WORKTREE
            | CLEAN_SESSION_WORKTREE
    )
}

/// Whether `name` is one of the six tools a `SessionToolRole::ConversationSpawner` is offered and
/// served: the four start tools — `StartSession`, `GetSessionStart`, `CancelSessionStart` and
/// `DescribeSessionStartOptions` — and the two answer tools, `AnswerSessionPermission` and
/// `AnswerSessionQuestion`, the answers to a prompt or a question of a session it started
/// (`#home-inbox` 6/8, 8/9).
pub fn is_conversation_spawner_tool(name: &str) -> bool {
    matches!(
        name,
        START_SESSION
            | GET_SESSION_START
            | CANCEL_SESSION_START
            | DESCRIBE_SESSION_START_OPTIONS
            | ANSWER_SESSION_PERMISSION
            | ANSWER_SESSION_QUESTION
    )
}

/// Whether `name` is a tool a `SessionToolRole::ConversationSpawner` is offered for the sessions
/// it started alone — `ReadSessionActivity`, so it can read the `request_id` its two answer tools
/// need (`#home-inbox` 11/11). The daemon serves such a call only when the target's changeset names
/// the caller as its `orchestrator_session_id`, and refuses any other as permission denied.
pub fn is_conversation_spawner_scoped_tool(name: &str) -> bool {
    name == READ_SESSION_ACTIVITY
}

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
        || is_project_home_tool(name)
        || is_project_home_git_tool(name)
        || crate::work_queue_tools::is_stack_tool(name)
        || crate::work_item_git_tools::is_stack_git_tool(name)
        || crate::session_message_tools::is_session_message_tool(name)
        || crate::session_file_tools::is_session_file_tool(name)
        || crate::base_freshness_tools::is_base_freshness_tool(name)
        || crate::path_access_tools::is_path_access_tool(name)
        || is_orchestrator_lsp_tool(name)
        || is_lsp_root_tool(name)
        || crate::task_tools::is_task_tool(name)
        || crate::host_tools::is_host_tool(name)
}

/// The tools answered through a reach rather than a single worktree root.
pub fn is_reach_tool(tool_name: &str) -> bool {
    matches!(tool_name, "Read" | "Grep" | "Glob")
}

/// Whether `name` is one of the three LSP root tools.
pub fn is_lsp_root_tool(name: &str) -> bool {
    matches!(name, ADD_LSP_ROOT | REMOVE_LSP_ROOT | LIST_LSP_ROOTS)
}

/// Whether `name` is one of the five `Lsp*` tools.
pub fn is_orchestrator_lsp_tool(name: &str) -> bool {
    matches!(
        name,
        "LspDiagnostics" | "LspDefinition" | "LspReferences" | "LspHover" | "LspSymbols"
    )
}

/// Whether `name` is one of the four automation tools.
pub fn is_automation_tool(name: &str) -> bool {
    AUTOMATION_TOOL_NAMES.contains(&name)
}

/// Whether `name` is one of the two metrics tools.
pub fn is_metrics_tool(name: &str) -> bool {
    METRICS_TOOL_NAMES.contains(&name)
}

/// Whether `name` is one of the four watch tools.
pub fn is_project_home_watch_tool(name: &str) -> bool {
    matches!(
        name,
        CREATE_SESSION_WATCH | LIST_SESSION_WATCHES | RENEW_SESSION_WATCH | CANCEL_SESSION_WATCH
    )
}

/// Whether `name` is one of the watch stream tools: `WaitSessionWatchEvents`, `ListSessionWaits`
/// or `StopSessionWait`.
pub fn is_project_home_watch_stream_tool(name: &str) -> bool {
    name == WAIT_SESSION_WATCH_EVENTS || name == LIST_SESSION_WAITS || name == STOP_SESSION_WAIT
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn read_session_activity_is_the_spawners_one_scoped_tool() {
        // Given the project-home tools a spawner could be offered
        // Then ReadSessionActivity is scoped to its own sessions
        assert!(is_conversation_spawner_scoped_tool("ReadSessionActivity"));
    }

    #[test]
    fn no_other_project_home_tool_is_scoped_to_a_spawners_sessions() {
        // Given the tools a spawner must not read or act on other sessions with
        for tool in [
            "ReadSessionTranscript",
            "ReadSessionTerminal",
            "SendSessionKeys",
            "ReleaseSessionTerminal",
            "ListProjectSessions",
            "ReadSessionWorktree",
            "DiffSessionWorktree",
            "WaitProjectNotifications",
            "TerminateSession",
            "NotifyOperator",
        ] {
            // Then none is a scoped spawner tool
            assert!(
                !is_conversation_spawner_scoped_tool(tool),
                "{tool} is not offered to a spawner"
            );
        }
    }
}
