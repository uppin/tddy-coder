//! Unit tests: `run_eval`'s own refusals, decided before the operator is asked (`#app-debug` n3).
//!
//! The call is admitted by hand — n1's gate is not what these tests are about.

mod support;

use support::{
    a_daemon_hosting_tddy_coder, OPERATOR, OPERATOR_OS_USER, TDDY_CODER_PROJECT, TDDY_CODER_SESSION,
};
use tddy_app_debug::api::admission::{Admitted, Caller, Grant, Principal};
use tddy_app_debug::api::refusal::RefusalCode;
use tddy_app_debug::api::window::EvalCall;
use tddy_app_debug::run_eval;

fn an_admitted_agent_call() -> Admitted {
    Admitted {
        caller: Caller {
            login: OPERATOR.to_string(),
            os_user: OPERATOR_OS_USER.to_string(),
            principal: Principal::Agent {
                session_id: TDDY_CODER_SESSION.to_string(),
            },
        },
        grant: Grant {
            session_id: TDDY_CODER_SESSION.to_string(),
            project_id: TDDY_CODER_PROJECT.to_string(),
            granted_by: OPERATOR.to_string(),
            granted_at_unix_ms: 1,
        },
        audit_id: "audit-eval-1".to_string(),
    }
}

#[tokio::test]
async fn a_script_over_16_kib_is_refused_before_the_operator_is_asked() {
    // Given an admitted call carrying a script longer than the limit
    let daemon = a_daemon_hosting_tddy_coder().start();
    let call = EvalCall {
        window_id: "window-1".to_string(),
        script: "x".repeat(16 * 1024 + 1),
        session_name: "fix the drawer".to_string(),
    };

    // When it is run
    let refused = run_eval(&daemon.tools, &an_admitted_agent_call(), call)
        .await
        .expect_err("an oversized script must not reach the prompt");

    // Then it is refused, naming the limit
    assert_eq!(
        refused.code,
        RefusalCode::FailedPrecondition,
        "{}",
        refused.reason
    );
    assert!(refused.reason.contains("16384"), "{}", refused.reason);
}

#[tokio::test]
async fn an_eval_on_a_window_that_is_not_attached_is_refused_as_not_found() {
    // Given an admitted call naming a window that never attached
    let daemon = a_daemon_hosting_tddy_coder().start();
    let call = EvalCall {
        window_id: "window-never-attached".to_string(),
        script: "return 1;".to_string(),
        session_name: "fix the drawer".to_string(),
    };

    // When it is run
    let refused = run_eval(&daemon.tools, &an_admitted_agent_call(), call)
        .await
        .expect_err("there is no window to ask");

    // Then it is refused as not found
    assert_eq!(refused.code, RefusalCode::NotFound, "{}", refused.reason);
}
