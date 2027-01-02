//! Acceptance tests: the app debug tools' daemon-owned, write-ahead audit trail (`#app-debug` n1,
//! PRD § Audit trail, threat T14, decision D9).

mod support;

use support::{a_daemon_hosting_tddy_coder, agent_token_for, OPERATOR, TDDY_CODER_SESSION};
use tddy_app_debug::api::admission::{Caller, Principal, ToolCall};
use tddy_app_debug::api::audit_outcome::AuditOutcome;
use tddy_app_debug::api::refusal::RefusalCode;
use tddy_app_debug::audit::AUDIT_FILE_NAME;
use tddy_app_debug::AuditLog;
use tddy_daemon_kernel_config::AppDebugToolsConfig;

fn a_list_windows_call() -> ToolCall {
    ToolCall {
        session_token: agent_token_for(TDDY_CODER_SESSION),
        session_id: TDDY_CODER_SESSION.to_string(),
        tool: "AppDebugListWindows".to_string(),
        args_json: "{}".to_string(),
        daemon_instance_id: String::new(),
        local_daemon_instance_id: "this-daemon".to_string(),
        window_id: None,
    }
}

fn the_operator() -> Caller {
    Caller {
        login: OPERATOR.to_string(),
        os_user: support::OPERATOR_OS_USER.to_string(),
        principal: Principal::User,
    }
}

#[tokio::test]
async fn every_call_writes_a_requested_record_before_dispatch_and_an_outcome_after() {
    // Given a session the operator switched on
    let daemon = a_daemon_hosting_tddy_coder().start();
    daemon.operator_sets_grant(TDDY_CODER_SESSION, true).await;
    let gate = daemon.tools.gate();

    // When its agent's call is admitted
    let admitted = gate
        .decide(&a_list_windows_call())
        .await
        .expect("the granted session's call is admitted");

    // Then the `requested` record is already written, before anything is dispatched
    let before_dispatch = daemon.tools.audit().latest(1).expect("audit readable");
    assert_eq!(
        (
            before_dispatch[0].phase,
            before_dispatch[0].audit_id.as_str(),
            before_dispatch[0].tool.as_str(),
            before_dispatch[0].session_id.as_str(),
            before_dispatch[0].principal.as_str(),
        ),
        (
            AuditOutcome::Requested,
            admitted.audit_id.as_str(),
            "AppDebugListWindows",
            TDDY_CODER_SESSION,
            "agent",
        )
    );

    // When the call finishes
    gate.finish(&admitted, AuditOutcome::Completed, "[]")
        .expect("the outcome is recorded");

    // Then its outcome follows under the same audit id, with the result's size
    let records = daemon.tools.audit().latest(2).expect("audit readable");
    assert_eq!(
        records
            .iter()
            .map(|record| (record.phase, record.audit_id.clone(), record.result_bytes))
            .collect::<Vec<_>>(),
        vec![
            (AuditOutcome::Completed, admitted.audit_id.clone(), 2),
            (AuditOutcome::Requested, admitted.audit_id.clone(), 0),
        ]
    );
}

#[tokio::test]
async fn an_unwritable_audit_directory_refuses_the_call() {
    // Given a session the operator switched on, whose audit trail then becomes unwritable
    let daemon = a_daemon_hosting_tddy_coder().start();
    daemon.operator_sets_grant(TDDY_CODER_SESSION, true).await;
    daemon.make_the_audit_trail_unwritable();

    // When a call is decided
    let refused = daemon
        .tools
        .gate()
        .decide(&a_list_windows_call())
        .await
        .expect_err("a call that cannot be audited must not run");

    // Then it is refused as unavailable, naming the audit trail
    assert_eq!(refused.code, RefusalCode::Unavailable);
    assert!(
        refused.reason.contains("audit"),
        "the refusal must name the audit trail, was: {}",
        refused.reason
    );
}

#[tokio::test]
async fn grants_revokes_and_toggle_changes_are_audited_with_their_actor() {
    // Given the daemon's tools, switched on in Settings
    let daemon = a_daemon_hosting_tddy_coder().start();

    // When the operator grants a session, revokes it, and switches the tools off
    daemon.operator_sets_grant(TDDY_CODER_SESSION, true).await;
    daemon.operator_sets_grant(TDDY_CODER_SESSION, false).await;
    daemon
        .tools
        .apply_settings(
            &the_operator(),
            AppDebugToolsConfig {
                enabled: false,
                ..AppDebugToolsConfig::default()
            },
        )
        .await
        .expect("the operator switches the tools off");

    // Then each change is in the trail, newest first, as the operator's
    let records = daemon.tools.audit().latest(3).expect("audit readable");
    assert_eq!(
        records
            .iter()
            .map(|r| (
                r.phase,
                r.login.as_str(),
                r.principal.as_str(),
                r.session_id.as_str()
            ))
            .collect::<Vec<_>>(),
        vec![
            (AuditOutcome::Toggle, OPERATOR, "user", ""),
            (AuditOutcome::Revoke, OPERATOR, "user", TDDY_CODER_SESSION),
            (AuditOutcome::Grant, OPERATOR, "user", TDDY_CODER_SESSION),
        ]
    );
}

#[test]
fn the_audit_file_is_rotated_at_startup_keeping_the_logs_max_rotated_count() {
    // Given an audit directory holding the current file and three earlier rotations
    let dir = tempfile::tempdir().expect("no temp dir");
    for earlier in [
        "app-debug.2026-12-01T00-00-00Z.jsonl",
        "app-debug.2026-12-02T00-00-00Z.jsonl",
        "app-debug.2026-12-03T00-00-00Z.jsonl",
    ] {
        std::fs::write(dir.path().join(earlier), "{}\n").expect("an earlier rotation is written");
    }
    std::fs::write(dir.path().join(AUDIT_FILE_NAME), "the last run's records\n")
        .expect("the current file is written");

    // When the daemon starts with the regular log retention of two rotated files
    AuditLog::at(dir.path().to_path_buf())
        .rotate_at_startup(2)
        .expect("rotation succeeds");

    // Then the current file was rotated aside, and only the two newest rotations remain
    let mut names: Vec<String> = std::fs::read_dir(dir.path())
        .expect("the audit directory is readable")
        .map(|entry| {
            entry
                .expect("a directory entry")
                .file_name()
                .to_string_lossy()
                .to_string()
        })
        .collect();
    names.sort();
    assert_eq!(names.len(), 2, "two rotations are kept: {names:?}");
    assert!(!names.contains(&AUDIT_FILE_NAME.to_string()));
    assert!(names.contains(&"app-debug.2026-12-03T00-00-00Z.jsonl".to_string()));
    let newest = names
        .iter()
        .find(|name| name.as_str() != "app-debug.2026-12-03T00-00-00Z.jsonl")
        .expect("the former current file is one of the two");
    assert_eq!(
        std::fs::read_to_string(dir.path().join(newest)).expect("the rotated file is readable"),
        "the last run's records\n"
    );
}
