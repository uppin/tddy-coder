//! Acceptance: an automation triggered by a session event — at once, or after a delay that a
//! further event restarts and a `cancel_on` event disarms — and the retired "stop main ten
//! minutes after it goes idle" expressed as one (`#automations` 3/4).
//!
//! The store is real, over a temporary data directory; the daemon's ports are a recording double.
//! Time is the test's: every call names its `now`.
//!
//! PRD: docs/ft/daemon/1-WIP/PRD-2026-12-02-automations-event-triggers.md

mod lifecycle_support;
mod support;

use std::sync::Arc;

use lifecycle_support::{
    an_engine, an_event, on_event, stop_main_ten_minutes_after_it_goes_idle, Done, LifecyclePorts,
};
use pretty_assertions::assert_eq;
use rstest::rstest;
use support::{ada_in_project_a, the_store_over, CHILD, MAIN, MINUTE_MS, NOW};
use tddy_automations::api::error::AutomationError;
use tddy_automations::api::ports::TargetState;
use tddy_automations::{Action, ArmedRun, Trigger};

const TEN_MINUTES_MS: u64 = 10 * MINUTE_MS;

#[tokio::test]
async fn an_idle_session_is_stopped_after_the_delay() {
    // Given main's idle-stop, and main going idle
    let data_dir = tempfile::tempdir().unwrap();
    let store = the_store_over(data_dir.path(), NOW);
    let ports = Arc::new(LifecyclePorts::default().with_session(MAIN, TargetState::Idle));
    store
        .create(
            &ada_in_project_a(),
            stop_main_ten_minutes_after_it_goes_idle(),
            NOW,
        )
        .unwrap();
    let engine = an_engine(&store, &ports);
    engine
        .on_session_event(&an_event(MAIN, "became_idle"), NOW)
        .await;

    // When ten minutes pass
    engine.tick(NOW + TEN_MINUTES_MS - 1).await;
    let before = ports.done();
    engine.tick(NOW + TEN_MINUTES_MS).await;

    // Then main is stopped then, and not a moment before
    assert_eq!(before, vec![]);
    assert_eq!(ports.done(), vec![Done::Stopped(MAIN.to_string())]);
}

#[tokio::test]
async fn becoming_active_before_the_delay_cancels_the_stop() {
    // Given main's armed idle-stop
    let data_dir = tempfile::tempdir().unwrap();
    let store = the_store_over(data_dir.path(), NOW);
    let ports = Arc::new(LifecyclePorts::default().with_session(MAIN, TargetState::Idle));
    let automation = store
        .create(
            &ada_in_project_a(),
            stop_main_ten_minutes_after_it_goes_idle(),
            NOW,
        )
        .unwrap();
    let engine = an_engine(&store, &ports);
    engine
        .on_session_event(&an_event(MAIN, "became_idle"), NOW)
        .await;

    // When main starts a turn five minutes later, and the original delay passes
    engine
        .on_session_event(&an_event(MAIN, "became_active"), NOW + 5 * MINUTE_MS)
        .await;
    engine.tick(NOW + TEN_MINUTES_MS).await;

    // Then nothing is stopped, and nothing is armed
    assert_eq!(ports.done(), vec![]);
    let after = store
        .get(&ada_in_project_a(), &automation.automation_id)
        .unwrap();
    assert_eq!(after.armed, vec![]);
}

#[tokio::test]
async fn a_repeated_event_restarts_the_delay() {
    // Given main went idle at NOW, and idle again (after a short turn) six minutes later
    let data_dir = tempfile::tempdir().unwrap();
    let store = the_store_over(data_dir.path(), NOW);
    let ports = Arc::new(LifecyclePorts::default().with_session(MAIN, TargetState::Idle));
    let automation = store
        .create(
            &ada_in_project_a(),
            on_event(
                &["became_idle"],
                &[MAIN],
                600,
                Action::StopSession {
                    session_id: MAIN.to_string(),
                },
            ),
            NOW,
        )
        .unwrap();
    let engine = an_engine(&store, &ports);
    engine
        .on_session_event(&an_event(MAIN, "became_idle"), NOW)
        .await;

    // When it becomes idle again at +6 min, and the first delay would have passed at +10
    engine
        .on_session_event(&an_event(MAIN, "became_idle"), NOW + 6 * MINUTE_MS)
        .await;
    engine.tick(NOW + TEN_MINUTES_MS).await;

    // Then the run waits for +16 min
    assert_eq!(ports.done(), vec![]);
    let after = store
        .get(&ada_in_project_a(), &automation.automation_id)
        .unwrap();
    assert_eq!(
        after.armed,
        vec![ArmedRun {
            session_id: MAIN.to_string(),
            due_at_unix_ms: NOW + 16 * MINUTE_MS,
        }]
    );
}

#[tokio::test]
async fn an_event_trigger_without_delay_runs_on_the_event() {
    // Given "when the child finishes a turn, post main a note"
    let data_dir = tempfile::tempdir().unwrap();
    let store = the_store_over(data_dir.path(), NOW);
    let ports = Arc::new(
        LifecyclePorts::default()
            .with_session(MAIN, TargetState::Idle)
            .with_session(CHILD, TargetState::Idle),
    );
    store
        .create(
            &ada_in_project_a(),
            on_event(
                &["turn_finished"],
                &[CHILD],
                0,
                Action::PostMessage {
                    session_id: MAIN.to_string(),
                    text: "the child finished a turn".to_string(),
                },
            ),
            NOW,
        )
        .unwrap();
    let engine = an_engine(&store, &ports);

    // When
    engine
        .on_session_event(&an_event(CHILD, "turn_finished"), NOW)
        .await;

    // Then
    assert_eq!(
        ports.done(),
        vec![Done::Message {
            session_id: MAIN.to_string(),
            text: "the child finished a turn".to_string(),
        }]
    );
}

#[tokio::test]
async fn an_event_of_another_session_or_kind_does_not_arm_it() {
    // Given main's idle-stop
    let data_dir = tempfile::tempdir().unwrap();
    let store = the_store_over(data_dir.path(), NOW);
    let ports = Arc::new(LifecyclePorts::default().with_session(MAIN, TargetState::Idle));
    let automation = store
        .create(
            &ada_in_project_a(),
            stop_main_ten_minutes_after_it_goes_idle(),
            NOW,
        )
        .unwrap();
    let engine = an_engine(&store, &ports);

    // When the child goes idle, and main finishes a turn
    engine
        .on_session_event(&an_event(CHILD, "became_idle"), NOW)
        .await;
    engine
        .on_session_event(&an_event(MAIN, "turn_finished"), NOW)
        .await;

    // Then
    let after = store
        .get(&ada_in_project_a(), &automation.automation_id)
        .unwrap();
    assert_eq!(after.armed, vec![]);
}

#[tokio::test]
async fn an_armed_run_survives_reopening_the_store() {
    // Given main's armed idle-stop, and a daemon restart five minutes later
    let data_dir = tempfile::tempdir().unwrap();
    let ports = Arc::new(LifecyclePorts::default().with_session(MAIN, TargetState::Idle));
    {
        let store = the_store_over(data_dir.path(), NOW);
        store
            .create(
                &ada_in_project_a(),
                stop_main_ten_minutes_after_it_goes_idle(),
                NOW,
            )
            .unwrap();
        an_engine(&store, &ports)
            .on_session_event(&an_event(MAIN, "became_idle"), NOW)
            .await;
    }
    let reopened = the_store_over(data_dir.path(), NOW + 5 * MINUTE_MS);

    // When the delay passes after the restart
    an_engine(&reopened, &ports)
        .tick(NOW + TEN_MINUTES_MS)
        .await;

    // Then main is stopped
    assert_eq!(ports.done(), vec![Done::Stopped(MAIN.to_string())]);
}

#[tokio::test]
async fn an_armed_run_missed_while_closed_is_skipped() {
    // Given main's armed idle-stop, and a daemon that is down past its due time
    let data_dir = tempfile::tempdir().unwrap();
    let ports = Arc::new(LifecyclePorts::default().with_session(MAIN, TargetState::Idle));
    let automation_id = {
        let store = the_store_over(data_dir.path(), NOW);
        let automation = store
            .create(
                &ada_in_project_a(),
                stop_main_ten_minutes_after_it_goes_idle(),
                NOW,
            )
            .unwrap();
        an_engine(&store, &ports)
            .on_session_event(&an_event(MAIN, "became_idle"), NOW)
            .await;
        automation.automation_id
    };

    // When it comes back up twenty minutes later
    let reopened = the_store_over(data_dir.path(), NOW + 20 * MINUTE_MS);
    an_engine(&reopened, &ports)
        .tick(NOW + 20 * MINUTE_MS)
        .await;

    // Then the missed run is dropped, not run late
    assert_eq!(ports.done(), vec![]);
    assert_eq!(
        reopened
            .get(&ada_in_project_a(), &automation_id)
            .unwrap()
            .armed,
        vec![]
    );
}

#[rstest]
#[case::became_idle_alone(&["became_idle"], None, vec!["became_active"])]
#[case::another_kind(&["turn_finished"], None, vec![])]
#[case::became_idle_among_others(&["became_idle", "ended"], None, vec![])]
#[case::named(&["became_idle"], Some(vec!["message"]), vec!["message"])]
fn cancel_on_defaults_to_became_active_for_an_idle_trigger_alone(
    #[case] kinds: &[&str],
    #[case] cancel_on: Option<Vec<&str>>,
    #[case] expected: Vec<&str>,
) {
    // Given
    let trigger = Trigger::Event {
        kinds: kinds.iter().map(|k| k.to_string()).collect(),
        session_ids: vec![MAIN.to_string()],
        delay_secs: 600,
        cancel_on: cancel_on.map(|kinds| kinds.iter().map(|k| k.to_string()).collect()),
    };

    // When
    let cancels = trigger.cancel_on_kinds();

    // Then
    assert_eq!(cancels, expected);
}

#[rstest]
#[case::activity(&["activity"], &[MAIN], 0, "activity")]
#[case::trunk_commit(&["trunk_commit"], &[MAIN], 0, "trunk_commit")]
#[case::work_queue(&["work_queue"], &[MAIN], 0, "work_queue")]
#[case::github_pr(&["github_pr"], &[MAIN], 0, "github_pr")]
#[case::unknown(&["sometimes"], &[MAIN], 0, "sometimes")]
#[case::no_kinds(&[], &[MAIN], 0, "kinds")]
#[case::no_sessions(&["became_idle"], &[], 0, "session_ids")]
#[case::a_delay_above_a_day(&["became_idle"], &[MAIN], 86_401, "86400")]
fn an_event_trigger_that_could_not_run_is_refused_naming_why(
    #[case] kinds: &[&str],
    #[case] session_ids: &[&str],
    #[case] delay_secs: u64,
    #[case] says: &str,
) {
    // Given
    let data_dir = tempfile::tempdir().unwrap();
    let store = the_store_over(data_dir.path(), NOW);
    let new = on_event(
        kinds,
        session_ids,
        delay_secs,
        Action::StopSession {
            session_id: MAIN.to_string(),
        },
    );

    // When
    let refused = store.create(&ada_in_project_a(), new, NOW);

    // Then
    let Err(AutomationError::InvalidTrigger(why)) = &refused else {
        panic!("refused as a trigger, got {refused:?}");
    };
    assert!(why.contains(says), "the refusal names {says:?}: {why}");
}
