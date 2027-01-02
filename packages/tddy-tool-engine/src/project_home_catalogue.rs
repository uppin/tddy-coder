use crate::automation_tools::automation_tool_defs;
use crate::catalog::tool_catalog;
use crate::lsp_root_tools::{lsp_root_tool_defs, orchestrator_lsp_tool_defs};
use crate::metrics_tools::metrics_tool_defs;
use crate::project_home_answer_tools::project_home_answer_tool_defs;
use crate::project_home_disk_refresh::refresh_worktree_disk_usage_tool_def;
use crate::project_home_git_tools::project_home_git_tool_defs;
use crate::project_home_inbox_tools::project_home_inbox_tool_defs;
use crate::project_home_lifecycle_tools::project_home_lifecycle_tool_defs;
use crate::project_home_notify_tools::notify_operator_tool_def;
use crate::project_home_terminal_tools::project_home_terminal_tool_defs;
use crate::project_home_terminate::terminate_session_tool_def;
use crate::project_home_tools::{
    DIFF_SESSION_WORKTREE, LIST_PROJECT_SESSIONS, READ_SESSION_WORKTREE,
};
use crate::project_home_turn_tools::project_home_turn_tool_defs;
use crate::project_home_watch_stream_tools::project_home_watch_stream_tool_defs;
use crate::project_home_watch_tools::project_home_watch_tool_defs;
use crate::project_home_worktree_tools::worktree_tool_defs;
use crate::session_follow::session_follow_tool_defs;
use crate::start_options::start_options_tool_def;
use serde_json::{json, Value};
use tddy_tool_engine_api::api::session_tool_role::SessionToolRole;
use tddy_tool_engine_api::api::start_session_args::{
    start_session_schema, start_session_schema_without_choices, StartChoices,
};
use tddy_tool_engine_contract::ToolDef;
use tddy_tool_engine_session_tools::base_freshness_tools::base_freshness_tool_defs;
use tddy_tool_engine_session_tools::path_access_tools::request_path_access_tool_def;
use tddy_tool_engine_session_tools::session_file_tools::session_file_tool_defs;
use tddy_tool_engine_session_tools::session_message_tools::session_message_tool_defs;
use tddy_tool_engine_session_tools::tool_names::{
    CANCEL_SESSION_START, GET_SESSION_START, START_SESSION,
};
use tddy_tool_engine_session_tools::tool_rules::{
    is_conversation_spawner_scoped_tool, is_conversation_spawner_tool, is_project_home_allowed_tool,
};
use tddy_tool_engine_session_tools::work_item_git_tools::stack_git_tool_defs;
use tddy_tool_engine_session_tools::work_queue_tools::stack_tool_defs;

use crate::project_home_target_host::target_host_property;
use tddy_tool_engine_session_tools::target_host::TARGET_DAEMON_INSTANCE_ID;

/// The exec tools a project-home session's agent is offered: exactly the tools
/// [`is_project_home_allowed_tool`] lets it run, in catalog order, then the four project-home tools,
/// then the seven project-home git tools (`#project-home` 7/7).
/// The same predicate the daemon's role guard applies at call time, so what is advertised and what
/// is executed cannot disagree.
///
/// `StartSession`'s schema here names no host or recipe choices
/// ([`start_session_schema_without_choices`]); [`session_offered_catalog`] is the daemon's answer,
/// with them.
pub fn project_home_offered_catalog() -> Vec<ToolDef> {
    project_home_catalog_with(start_session_schema_without_choices())
}

/// The exec tools a session's agent is offered, by whether it is a project-home session: the
/// project-home catalog for one, with `StartSession`'s schema offering `choices` — the daemon's
/// eligible hosts and supported recipes — and the daemon-wide catalog for any other. The one place
/// that answer is decided, for every host that answers `ListExecTools` (the token route and the
/// jail's bridge).
pub fn session_offered_catalog(is_project_home: bool, choices: &StartChoices) -> Vec<ToolDef> {
    if is_project_home {
        project_home_catalog_with(start_session_schema(choices))
    } else {
        // Every role messages the sessions it may address (`#activity-wake` 5/5).
        tool_catalog()
            .into_iter()
            .chain(session_message_tool_defs())
            .collect()
    }
}

/// [`session_offered_catalog`] by [`SessionToolRole`]: a conversation spawner is offered the
/// daemon-wide catalog and `is_conversation_spawner_tool`'s six, `StartSession` offering
/// `choices`.
pub fn session_offered_catalog_for(role: SessionToolRole, choices: &StartChoices) -> Vec<ToolDef> {
    match role {
        SessionToolRole::ProjectHome => session_offered_catalog(true, choices),
        SessionToolRole::Ordinary => session_offered_catalog(false, choices),
        SessionToolRole::ConversationSpawner => tool_catalog()
            .into_iter()
            .chain(
                project_home_tool_defs_with(start_session_schema(choices))
                    .into_iter()
                    .filter(|tool| {
                        is_conversation_spawner_tool(&tool.name)
                            || is_conversation_spawner_scoped_tool(&tool.name)
                    }),
            )
            .chain(session_message_tool_defs())
            .collect(),
    }
}

pub(crate) fn project_home_catalog_with(start_schema: Value) -> Vec<ToolDef> {
    tool_catalog()
        .into_iter()
        .filter(|tool| is_project_home_allowed_tool(&tool.name))
        .chain(project_home_tool_defs_with(start_schema))
        .chain(project_home_git_tool_defs())
        .chain(stack_tool_defs())
        .chain(stack_git_tool_defs())
        .chain(session_message_tool_defs())
        .chain(session_file_tool_defs())
        .chain(base_freshness_tool_defs())
        .chain([request_path_access_tool_def()])
        .chain(orchestrator_lsp_tool_defs())
        .chain(lsp_root_tool_defs())
        .collect()
}

/// The project-home tools' definitions, as a client registers them before the daemon is asked:
/// `StartSession`'s schema names no host or recipe choices
/// ([`start_session_schema_without_choices`]).
pub fn project_home_tool_defs() -> Vec<ToolDef> {
    project_home_tool_defs_with(start_session_schema_without_choices())
}

pub(crate) fn project_home_tool_defs_with(start_schema: Value) -> Vec<ToolDef> {
    let mut defs = vec![
        tool_def(
            LIST_PROJECT_SESSIONS,
            "List the other sessions of this project on every host, with their host (daemon_instance_id, and host_label as the dashboard names it), worktree, activity and status. A host that does not answer is named in unreachable_hosts.",
            json!({ "type": "object", "properties": {}, "additionalProperties": false }),
        ),
        tool_def(
            START_SESSION,
            "Start a session in this project, with any option the New-session form offers, on this host or another eligible one. It is recorded as started by this project-home session on the host that holds it. It returns at once with start_id, task_id and daemon_instance_id: poll the start with GetSessionStart, stop it with CancelSessionStart. A start the form would refuse outright (a CLI session without a model, a branch another session owns) is refused now, naming why. A start whose session type emits no progress (tool, sandboxed and stack-child starts) reads running until its outcome.",
            start_schema,
        ),
        tool_def(
            GET_SESSION_START,
            "Read a start by start_id: its state (running, succeeded, failed or cancelled), the step it is in and that step's status, the clone's progress, and once it succeeded its session_id, branch and worktree, or once it failed or was cancelled, why.",
            json!({
                "type": "object",
                "properties": { "start_id": { "type": "string" } },
                "required": ["start_id"]
            }),
        ),
        tool_def(
            CANCEL_SESSION_START,
            "Cancel a start by start_id while it is running, on whichever host runs it. It returns at once; the start reads cancelled once it has stopped, and a session it had already created is removed.",
            json!({
                "type": "object",
                "properties": { "start_id": { "type": "string" } },
                "required": ["start_id"]
            }),
        ),
        tool_def(
            READ_SESSION_WORKTREE,
            "Read a file, or list a directory, in another session's worktree of this project.",
            json!({
                "type": "object",
                "properties": {
                    "session_id": { "type": "string" },
                    "path": { "type": "string", "description": "Relative to the worktree root; empty for the root." },
                    TARGET_DAEMON_INSTANCE_ID: target_host_property()
                },
                "required": ["session_id"]
            }),
        ),
        tool_def(
            DIFF_SESSION_WORKTREE,
            "Diff another session's worktree of this project against its base, including uncommitted and untracked files.",
            json!({
                "type": "object",
                "properties": {
                    "session_id": { "type": "string" },
                    TARGET_DAEMON_INSTANCE_ID: target_host_property()
                },
                "required": ["session_id"]
            }),
        ),
    ];
    defs.push(start_options_tool_def());
    defs.extend(worktree_tool_defs());
    defs.extend(session_follow_tool_defs());
    defs.extend(project_home_terminal_tool_defs());
    defs.extend(project_home_answer_tool_defs());
    defs.extend(project_home_inbox_tool_defs());
    defs.extend(project_home_watch_tool_defs());
    defs.extend(project_home_watch_stream_tool_defs());
    defs.extend(automation_tool_defs());
    defs.extend(metrics_tool_defs());
    defs.extend(tddy_tool_engine_session_tools::task_tools::task_tool_defs());
    defs.extend(tddy_tool_engine_session_tools::host_tools::host_tool_defs());
    defs.extend(project_home_turn_tool_defs());
    defs.extend(project_home_lifecycle_tool_defs());
    defs.extend(terminate_session_tool_def());
    defs.extend(refresh_worktree_disk_usage_tool_def());
    defs.push(notify_operator_tool_def());
    defs
}

pub(crate) use tddy_tool_engine_session_tools::tool_def::tool_def;
