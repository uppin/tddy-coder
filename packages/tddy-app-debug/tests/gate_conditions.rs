//! The gate's conditions one at a time (`#app-debug` n1, PRD § Gate, conditions 1–7): each failing
//! condition refuses with its own code, and every refusal is audited with the reason the caller was
//! told.

mod support;

use support::{
    a_daemon_hosting_tddy_coder, agent_token_for, RunningTools, OPERATOR_TOKEN, OTHER_USERS_TOKEN,
    TDDY_CODER_PROJECT, TDDY_CODER_SESSION,
};
use tddy_app_debug::api::admission::ToolCall;
use tddy_app_debug::api::audit_outcome::AuditOutcome;
use tddy_app_debug::api::refusal::{Refusal, RefusalCode};

const THIS_DAEMON: &str = "daemon-local";

/// `AppDebugListWindows` from the tddy-coder session's own agent, served here.
fn a_list_windows_call() -> ToolCall {
    ToolCall {
        session_token: agent_token_for(TDDY_CODER_SESSION),
        session_id: TDDY_CODER_SESSION.to_string(),
        tool: "AppDebugListWindows".to_string(),
        args_json: "{}".to_string(),
        daemon_instance_id: String::new(),
        local_daemon_instance_id: THIS_DAEMON.to_string(),
        window_id: None,
    }
}

/// Decide `call` and expect a refusal of class `code`, whose reason is the latest audited one.
async fn expect_refused(daemon: &RunningTools, call: &ToolCall, code: RefusalCode) -> Refusal {
    let refusal = daemon
        .tools
        .gate()
        .decide(call)
        .await
        .expect_err("the gate must refuse this call");
    assert_eq!(refusal.code, code, "refused as {:?}", refusal.reason);
    assert!(!refusal.reason.is_empty(), "a refusal names its reason");
    let audited = daemon
        .tools
        .audit()
        .latest(1)
        .expect("the audit trail is readable")
        .remove(0);
    assert_eq!(
        (audited.phase, audited.reason.as_str()),
        (AuditOutcome::Refused, refusal.reason.as_str())
    );
    refusal
}

#[tokio::test]
async fn a_call_while_the_tools_are_switched_off_is_refused_as_a_failed_precondition() {
    // Given a granted session on a daemon whose Settings toggle is off
    let daemon = a_daemon_hosting_tddy_coder().switched_off().start();
    daemon.operator_sets_grant(TDDY_CODER_SESSION, true).await;

    // When its agent lists windows
    // Then condition 1 refuses it
    expect_refused(
        &daemon,
        &a_list_windows_call(),
        RefusalCode::FailedPrecondition,
    )
    .await;
}

#[tokio::test]
async fn a_session_the_operator_never_switched_on_is_refused_as_permission_denied() {
    // Given the tools on, and no grant for the session
    let daemon = a_daemon_hosting_tddy_coder().start();

    // When its agent lists windows
    // Then condition 2 refuses it
    expect_refused(
        &daemon,
        &a_list_windows_call(),
        RefusalCode::PermissionDenied,
    )
    .await;
}

#[tokio::test]
async fn a_token_that_resolves_to_nobody_is_refused_as_permission_denied() {
    // Given a granted session
    let daemon = a_daemon_hosting_tddy_coder().start();
    daemon.operator_sets_grant(TDDY_CODER_SESSION, true).await;

    // When a call arrives with a token the daemon cannot verify
    let call = ToolCall {
        session_token: "forged".to_string(),
        ..a_list_windows_call()
    };

    // Then condition 4 refuses it
    expect_refused(&daemon, &call, RefusalCode::PermissionDenied).await;
}

#[tokio::test]
async fn another_users_token_is_not_bound_to_the_operators_session() {
    // Given the operator's granted session
    let daemon = a_daemon_hosting_tddy_coder().start();
    daemon.operator_sets_grant(TDDY_CODER_SESSION, true).await;

    // When another mapped user calls on that session with their own user token
    let call = ToolCall {
        session_token: OTHER_USERS_TOKEN.to_string(),
        ..a_list_windows_call()
    };

    // Then condition 4 refuses it
    expect_refused(&daemon, &call, RefusalCode::PermissionDenied).await;
}

#[tokio::test]
async fn a_call_naming_a_peer_daemon_is_refused_as_a_failed_precondition() {
    // Given a granted session
    let daemon = a_daemon_hosting_tddy_coder().start();
    daemon.operator_sets_grant(TDDY_CODER_SESSION, true).await;

    // When the call names another daemon instance
    let call = ToolCall {
        daemon_instance_id: "daemon-peer".to_string(),
        ..a_list_windows_call()
    };

    // Then condition 5 refuses it
    expect_refused(&daemon, &call, RefusalCode::FailedPrecondition).await;
}

#[tokio::test]
async fn a_call_addressing_an_unknown_window_is_refused_as_not_found() {
    // Given a granted session and no window with the id the call names
    let daemon = a_daemon_hosting_tddy_coder().start();
    daemon.operator_sets_grant(TDDY_CODER_SESSION, true).await;
    let call = ToolCall {
        window_id: Some("window-that-never-attached".to_string()),
        ..a_list_windows_call()
    };

    // When it is decided
    // Then condition 6 refuses it
    expect_refused(&daemon, &call, RefusalCode::NotFound).await;
}

#[tokio::test]
async fn the_operators_own_token_is_admitted_and_audited_as_the_user() {
    // Given a granted session
    let daemon = a_daemon_hosting_tddy_coder().start();
    daemon.operator_sets_grant(TDDY_CODER_SESSION, true).await;

    // When the operator invokes the tool from the Inspector with their own token
    let admitted = daemon
        .tools
        .gate()
        .decide(&ToolCall {
            session_token: OPERATOR_TOKEN.to_string(),
            ..a_list_windows_call()
        })
        .await
        .expect("the operator may invoke a tool on their own granted session");

    // Then the grant is the one recorded at grant time, and the request is audited as the user's
    assert_eq!(admitted.grant.project_id, TDDY_CODER_PROJECT);
    let audited = daemon
        .tools
        .audit()
        .latest(1)
        .expect("the audit trail is readable")
        .remove(0);
    assert_eq!(
        (audited.phase, audited.principal.as_str(), audited.audit_id),
        (AuditOutcome::Requested, "user", admitted.audit_id)
    );
}

#[tokio::test]
async fn finishing_an_admitted_call_records_its_result_size_and_hash_under_its_audit_id() {
    // Given an admitted call
    let daemon = a_daemon_hosting_tddy_coder().start();
    daemon.operator_sets_grant(TDDY_CODER_SESSION, true).await;
    let gate = daemon.tools.gate();
    let admitted = gate
        .decide(&a_list_windows_call())
        .await
        .expect("a granted session's agent is admitted");

    // When it completes with a result
    let result = r#"{"windows":[]}"#;
    gate.finish(&admitted, AuditOutcome::Completed, result)
        .expect("the outcome is written");

    // Then the outcome record carries the result's size and SHA-256
    let audited = daemon
        .tools
        .audit()
        .latest(1)
        .expect("the audit trail is readable")
        .remove(0);
    assert_eq!(
        (
            audited.phase,
            audited.audit_id.as_str(),
            audited.result_bytes,
            audited.result_sha256.as_str()
        ),
        (
            AuditOutcome::Completed,
            admitted.audit_id.as_str(),
            result.len() as u64,
            "59c32ea13d4c738db04796606168866288dbae6d49018756717679dbdf22adf6"
        )
    );
}

#[tokio::test]
async fn the_status_names_the_eligible_projects_and_is_effective_only_when_switched_on() {
    // Given one daemon switched on and one switched off, both hosting the tddy-coder project
    let on = a_daemon_hosting_tddy_coder().start();
    let off = a_daemon_hosting_tddy_coder().switched_off().start();

    // When each reports its status
    let (on, off) = (on.tools.status(), off.tools.status());

    // Then both are eligible on the same project, and only the switched-on one is effective
    assert_eq!(
        (on.eligible, on.effective, off.eligible, off.effective),
        (true, true, true, false)
    );
    assert_eq!(
        on.eligible_projects
            .iter()
            .map(|project| project.project_id.as_str())
            .collect::<Vec<_>>(),
        vec![TDDY_CODER_PROJECT]
    );
}
