//! Acceptance: the `stop_session` and `resume_session` actions run when due whatever the target's
//! activity, and are skipped when there is nothing to do (`#automations` 3/4).
//!
//! PRD: docs/ft/daemon/1-WIP/PRD-2026-12-02-automations-event-triggers.md

mod lifecycle_support;
mod support;

use std::sync::Arc;

use lifecycle_support::{an_engine, Done, LifecyclePorts};
use pretty_assertions::assert_eq;
use support::{ada_in_project_a, the_store_over, MAIN, MINUTE_MS, NOW};
use tddy_automations::api::ports::TargetState;
use tddy_automations::{Action, NewAutomation, RunOutcome, RunRecord, SkipReason, Trigger};

/// Half an hour after [`NOW`]: when a half-hourly automation created at `NOW` is first due.
const FIRST_DUE: u64 = NOW + 30 * MINUTE_MS;

fn half_hourly(action: Action) -> NewAutomation {
    NewAutomation {
        name: "lifecycle".to_string(),
        trigger: Trigger::Interval { every_secs: 1_800 },
        action,
        enabled: true,
        created_by_session_id: MAIN.to_string(),
    }
}

fn stop_main() -> Action {
    Action::StopSession {
        session_id: MAIN.to_string(),
    }
}

fn resume_main_with(text: Option<&str>) -> Action {
    Action::ResumeSession {
        session_id: MAIN.to_string(),
        text: text.map(str::to_string),
    }
}

#[tokio::test]
async fn stop_session_stops_a_running_target_whatever_its_activity() {
    // Given main mid-turn when its stop comes due
    let data_dir = tempfile::tempdir().unwrap();
    let store = the_store_over(data_dir.path(), NOW);
    let ports = Arc::new(LifecyclePorts::default().with_session(MAIN, TargetState::Busy));
    let automation = store
        .create(&ada_in_project_a(), half_hourly(stop_main()), NOW)
        .unwrap();

    // When
    an_engine(&store, &ports).tick(FIRST_DUE).await;

    // Then it is stopped now, not held for its turn to end
    assert_eq!(ports.done(), vec![Done::Stopped(MAIN.to_string())]);
    let after = store
        .get(&ada_in_project_a(), &automation.automation_id)
        .unwrap();
    assert_eq!(
        (after.state.last_run, after.state.pending),
        (
            Some(RunRecord {
                at_unix_ms: FIRST_DUE,
                outcome: RunOutcome::Delivered,
            }),
            None
        )
    );
}

#[tokio::test]
async fn stop_session_of_a_stopped_target_is_skipped() {
    // Given
    let data_dir = tempfile::tempdir().unwrap();
    let store = the_store_over(data_dir.path(), NOW);
    let ports = Arc::new(LifecyclePorts::default().with_session(MAIN, TargetState::Stopped));
    let automation = store
        .create(&ada_in_project_a(), half_hourly(stop_main()), NOW)
        .unwrap();

    // When
    an_engine(&store, &ports).tick(FIRST_DUE).await;

    // Then
    assert_eq!(ports.done(), vec![]);
    assert_eq!(
        store
            .get(&ada_in_project_a(), &automation.automation_id)
            .unwrap()
            .state
            .last_run,
        Some(RunRecord {
            at_unix_ms: FIRST_DUE,
            outcome: RunOutcome::Skipped {
                reason: SkipReason::TargetStopped
            },
        })
    );
}

#[tokio::test]
async fn resume_session_resumes_a_stopped_target_with_its_text() {
    // Given a stopped main, resumed every half hour with a morning prompt
    let data_dir = tempfile::tempdir().unwrap();
    let store = the_store_over(data_dir.path(), NOW);
    let ports = Arc::new(LifecyclePorts::default().with_session(MAIN, TargetState::Stopped));
    store
        .create(
            &ada_in_project_a(),
            half_hourly(resume_main_with(Some("good morning: review open PRs"))),
            NOW,
        )
        .unwrap();

    // When
    an_engine(&store, &ports).tick(FIRST_DUE).await;

    // Then
    assert_eq!(
        ports.done(),
        vec![Done::Resumed {
            session_id: MAIN.to_string(),
            text: Some("good morning: review open PRs".to_string()),
        }]
    );
}

#[tokio::test]
async fn resume_session_of_a_running_target_is_skipped_as_already_running() {
    // Given main running and idle
    let data_dir = tempfile::tempdir().unwrap();
    let store = the_store_over(data_dir.path(), NOW);
    let ports = Arc::new(LifecyclePorts::default().with_session(MAIN, TargetState::Idle));
    let automation = store
        .create(
            &ada_in_project_a(),
            half_hourly(resume_main_with(None)),
            NOW,
        )
        .unwrap();

    // When
    an_engine(&store, &ports).tick(FIRST_DUE).await;

    // Then
    assert_eq!(ports.done(), vec![]);
    assert_eq!(
        store
            .get(&ada_in_project_a(), &automation.automation_id)
            .unwrap()
            .state
            .last_run,
        Some(RunRecord {
            at_unix_ms: FIRST_DUE,
            outcome: RunOutcome::Skipped {
                reason: SkipReason::AlreadyRunning
            },
        })
    );
}
