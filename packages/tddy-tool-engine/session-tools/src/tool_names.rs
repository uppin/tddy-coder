//! The names of a project's main's tools, of the automation and metrics tools, of the watch tools
//! and of the LSP root tools.

// The project-home session tools.
pub const LIST_PROJECT_SESSIONS: &str = "ListProjectSessions";
pub const START_SESSION: &str = "StartSession";
pub const GET_SESSION_START: &str = "GetSessionStart";
pub const CANCEL_SESSION_START: &str = "CancelSessionStart";
pub const DESCRIBE_SESSION_START_OPTIONS: &str = "DescribeSessionStartOptions";
pub const READ_SESSION_WORKTREE: &str = "ReadSessionWorktree";
pub const DIFF_SESSION_WORKTREE: &str = "DiffSessionWorktree";
pub const LIST_WORKTREES: &str = "ListWorktrees";
pub const GET_WORKTREE: &str = "GetWorktree";
pub const READ_SESSION_ACTIVITY: &str = "ReadSessionActivity";
pub const READ_SESSION_TRANSCRIPT: &str = "ReadSessionTranscript";
pub const TERMINATE_SESSION: &str = "TerminateSession";
pub const REFRESH_WORKTREE_DISK_USAGE: &str = "RefreshWorktreeDiskUsage";

// The terminal tools.
pub const READ_SESSION_TERMINAL: &str = "ReadSessionTerminal";
pub const CLAIM_SESSION_TERMINAL: &str = "ClaimSessionTerminal";
pub const SEND_SESSION_KEYS: &str = "SendSessionKeys";
/// Give back a terminal this session claimed (`#orchestra` 7/9).
pub const RELEASE_SESSION_TERMINAL: &str = "ReleaseSessionTerminal";

// The answer, notification and turn tools.
pub const ANSWER_SESSION_PERMISSION: &str = "AnswerSessionPermission";
pub const ANSWER_SESSION_QUESTION: &str = "AnswerSessionQuestion";
pub const WAIT_PROJECT_NOTIFICATIONS: &str = "WaitProjectNotifications";
pub const READ_PROJECT_NOTIFICATIONS: &str = "ReadProjectNotifications";
pub const NOTIFY_OPERATOR: &str = "NotifyOperator";
pub const SEND_SESSION_MESSAGE: &str = "SendSessionMessage";
pub const RESUME_SESSION: &str = "ResumeSession";

// The lifecycle tools.
pub const SET_SESSION_MARK: &str = "SetSessionMark";
pub const RENAME_SESSION: &str = "RenameSession";
pub const DELETE_SESSION: &str = "DeleteSession";
pub const CLEAR_WORKTREE: &str = "ClearWorktree";
pub const DELETE_WORKTREE: &str = "DeleteWorktree";
pub const RESTORE_WORKTREE: &str = "RestoreWorktree";

// The git tools.
pub const COMMIT_SESSION_WORKTREE: &str = "CommitSessionWorktree";
pub const PUSH_SESSION_BRANCH: &str = "PushSessionBranch";
pub const REBASE_SESSION_BRANCH: &str = "RebaseSessionBranch";
pub const STASH_SESSION_WORKTREE: &str = "StashSessionWorktree";
pub const RESET_SESSION_WORKTREE: &str = "ResetSessionWorktree";
pub const CHECKOUT_SESSION_WORKTREE: &str = "CheckoutSessionWorktree";
pub const CLEAN_SESSION_WORKTREE: &str = "CleanSessionWorktree";

// The watch tools and the watch stream tools.
pub const CREATE_SESSION_WATCH: &str = "CreateSessionWatch";
pub const LIST_SESSION_WATCHES: &str = "ListSessionWatches";
pub const RENEW_SESSION_WATCH: &str = "RenewSessionWatch";
pub const CANCEL_SESSION_WATCH: &str = "CancelSessionWatch";
pub const WAIT_SESSION_WATCH_EVENTS: &str = "WaitSessionWatchEvents";
/// Lists the caller's pending waits: each `{wait_id, watch_ids, session_ids, kinds,
/// started_at_unix_ms, deadline_unix_ms}`.
/// Feature: docs/dev/1-WIP/2026-11-30-visible-cancellable-waits.md
pub const LIST_SESSION_WAITS: &str = "ListSessionWaits";
/// Stops one of the caller's pending waits by `wait_id`; answers `{wait_id, cause, other_wait_ids}`.
pub const STOP_SESSION_WAIT: &str = "StopSessionWait";

// The automation tools.
pub const CREATE_AUTOMATION: &str = "CreateAutomation";
pub const LIST_AUTOMATIONS: &str = "ListAutomations";
pub const UPDATE_AUTOMATION: &str = "UpdateAutomation";
pub const DELETE_AUTOMATION: &str = "DeleteAutomation";

// The metrics tools.
pub const LIST_METRIC_SERIES: &str = "ListMetricSeries";
pub const QUERY_METRIC: &str = "QueryMetric";

/// The four automation tools, in the order the catalog lists them.
pub const AUTOMATION_TOOL_NAMES: [&str; 4] = [
    CREATE_AUTOMATION,
    LIST_AUTOMATIONS,
    UPDATE_AUTOMATION,
    DELETE_AUTOMATION,
];
pub const METRICS_TOOL_NAMES: [&str; 2] = [LIST_METRIC_SERIES, QUERY_METRIC];

// The LSP root tools.
pub const ADD_LSP_ROOT: &str = "AddLspRoot";
pub const REMOVE_LSP_ROOT: &str = "RemoveLspRoot";
pub const LIST_LSP_ROOTS: &str = "ListLspRoots";
