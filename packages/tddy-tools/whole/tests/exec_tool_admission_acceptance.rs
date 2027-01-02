//! Acceptance: which of the exec tools the server is given a session's agent is advertised.
//!
//! These read the real definitions (`tddy_tool_engine::agent_tool_defs`), which only a wiring part
//! may name. The rules that need no definitions are tested beside
//! `tddy_tools::exec_tool_admission`.

use tddy_session_tool_client::SessionExecToolAnswer;
use tddy_tool_engine::agent_tool_defs::agent_tool_defs;
use tddy_tool_engine::project_home_tools::project_home_offered_catalog;
use tddy_tools::exec_tool_admission::{admission_from_answer, static_exec_tool_names, ExecCatalog};

fn advertised_exec_names(admitted: &[String]) -> Vec<String> {
    let catalog = ExecCatalog::new(agent_tool_defs());
    let mut names: Vec<String> = static_exec_tool_names()
        .into_iter()
        .chain(catalog.given_tool_defs().into_iter().map(|tool| tool.name))
        .filter(|name| catalog.is_advertised(name, admitted))
        .collect();
    names.sort();
    names.dedup();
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
            "work_queue_set_limits",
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
            "work_item_open_pr",
            "work_item_ask_operator",
            "work_item_withdraw_question",
            "work_item_report",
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
fn an_admitted_answer_is_advertised_exactly_as_the_daemon_gave_it() {
    // Given the daemon's answer for a project-home session
    let names: Vec<String> = project_home_offered_catalog()
        .into_iter()
        .map(|tool| tool.name)
        .collect();
    let catalog = ExecCatalog::new(agent_tool_defs());

    // When the admission is read
    let admitted = admission_from_answer(SessionExecToolAnswer::Admitted(names.clone()))
        .expect("an admitted answer is not refused");

    // Then the advertised set is that answer
    assert_eq!(admitted, names);
    assert!(!catalog.is_advertised("ReadSessionWorktree", &[]));
    assert!(catalog.is_advertised("ReadSessionWorktree", &admitted));
}
