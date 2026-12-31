//! Acceptance: a project's automations are kept on this host, per project and OS user, across a
//! daemon restart, within their limits (`#automations` 2/4).
//!
//! The store is opened over a real data directory; "a restart" is a second store opened over the
//! first one's directory at a later "now".
//!
//! PRD: docs/ft/daemon/1-WIP/PRD-2026-12-02-automations-engine-schedules.md

mod support;

use pretty_assertions::assert_eq;
use support::{
    ada_in_project_a, ada_in_project_b, an_automation, grace_in_project_a, the_store_over, CHILD,
    MAIN, MINUTE_MS, NOW, ORCHESTRATOR,
};
use tddy_automations::api::error::AutomationError;
use tddy_automations::limits::MAX_AUTOMATIONS_PER_PROJECT;
use tddy_automations::{Action, AutomationPatch, RunState, Trigger};

#[test]
fn a_created_automation_is_listed_with_its_next_run() {
    // Given
    let data_dir = tempfile::tempdir().unwrap();
    let store = the_store_over(data_dir.path(), NOW);

    // When
    let created = an_automation().named("review PRs").every(1_800).created_in(
        &store,
        &ada_in_project_a(),
        NOW,
    );

    // Then
    assert_eq!(store.list(&ada_in_project_a()), vec![created.clone()]);
    assert_eq!(created.name, "review PRs");
    assert_eq!(
        created.state,
        RunState {
            next_run_at_unix_ms: Some(NOW + 30 * MINUTE_MS),
            last_run: None,
            pending: None,
        }
    );
    assert_eq!(created.created_by_session_id, MAIN);
}

#[test]
fn automations_survive_reopening_the_store() {
    // Given
    let data_dir = tempfile::tempdir().unwrap();
    let created = an_automation().created_in(
        &the_store_over(data_dir.path(), NOW),
        &ada_in_project_a(),
        NOW,
    );

    // When the daemon restarts a minute later
    let reopened = the_store_over(data_dir.path(), NOW + MINUTE_MS);

    // Then
    assert_eq!(reopened.list(&ada_in_project_a()), vec![created]);
}

#[test]
fn the_projects_registry_beside_the_project_directories_is_not_an_automation_store() {
    // Given a data directory whose projects directory holds the registry file a project keeps —
    // `projects.yaml` — beside the project directories themselves
    let data_dir = tempfile::tempdir().unwrap();
    let projects_dir = data_dir.path().join("projects");
    std::fs::create_dir_all(projects_dir.join(ada_in_project_a().project_id)).unwrap();
    std::fs::write(projects_dir.join("projects.yaml"), "projects: []\n").unwrap();
    let created = an_automation().created_in(
        &the_store_over(data_dir.path(), NOW),
        &ada_in_project_a(),
        NOW,
    );

    // When the store is reopened over the same data directory
    let reopened = the_store_over(data_dir.path(), NOW + MINUTE_MS);

    // Then the registry file did not stop it, and the automation is still there
    assert_eq!(reopened.list(&ada_in_project_a()), vec![created]);
}

#[test]
fn a_run_missed_while_closed_is_skipped_on_reopen() {
    // Given a half-hourly automation, and a daemon that is down for 100 minutes
    let data_dir = tempfile::tempdir().unwrap();
    let created = an_automation().every(1_800).created_in(
        &the_store_over(data_dir.path(), NOW),
        &ada_in_project_a(),
        NOW,
    );

    // When it comes back up
    let reopened = the_store_over(data_dir.path(), NOW + 100 * MINUTE_MS);

    // Then its next run is the next one after now, and nothing ran for the three it missed
    let after = reopened
        .get(&ada_in_project_a(), &created.automation_id)
        .unwrap();
    assert_eq!(after.state.next_run_at_unix_ms, Some(NOW + 120 * MINUTE_MS));
    assert_eq!(after.state.last_run, None);
}

#[test]
fn the_thirty_third_automation_of_a_project_is_refused() {
    // Given a project holding as many automations as it may
    let data_dir = tempfile::tempdir().unwrap();
    let store = the_store_over(data_dir.path(), NOW);
    for n in 0..MAX_AUTOMATIONS_PER_PROJECT {
        an_automation()
            .named(&format!("automation {n}"))
            .created_in(&store, &ada_in_project_a(), NOW);
    }

    // When
    let refused = store.create(&ada_in_project_a(), an_automation().build(), NOW);

    // Then
    assert_eq!(
        refused,
        Err(AutomationError::TooMany {
            limit: MAX_AUTOMATIONS_PER_PROJECT
        })
    );
}

#[test]
fn another_project_may_still_create_when_one_is_full() {
    // Given project A is full
    let data_dir = tempfile::tempdir().unwrap();
    let store = the_store_over(data_dir.path(), NOW);
    for n in 0..MAX_AUTOMATIONS_PER_PROJECT {
        an_automation()
            .named(&format!("automation {n}"))
            .created_in(&store, &ada_in_project_a(), NOW);
    }

    // When
    let created = store.create(&ada_in_project_b(), an_automation().build(), NOW);

    // Then
    assert!(created.is_ok(), "project B has its own limit: {created:?}");
}

#[test]
fn another_users_automations_are_not_listed() {
    // Given grace's automation in the same project
    let data_dir = tempfile::tempdir().unwrap();
    let store = the_store_over(data_dir.path(), NOW);
    an_automation().created_in(&store, &grace_in_project_a(), NOW);

    // When
    let adas = store.list(&ada_in_project_a());

    // Then
    assert_eq!(adas, vec![]);
}

#[test]
fn updating_the_trigger_recomputes_the_next_run() {
    // Given a half-hourly automation created at NOW
    let data_dir = tempfile::tempdir().unwrap();
    let store = the_store_over(data_dir.path(), NOW);
    let created = an_automation()
        .every(1_800)
        .created_in(&store, &ada_in_project_a(), NOW);

    // When ten minutes later it is made hourly
    let updated = store
        .update(
            &ada_in_project_a(),
            &created.automation_id,
            AutomationPatch {
                trigger: Some(Trigger::Interval { every_secs: 3_600 }),
                ..AutomationPatch::default()
            },
            NOW + 10 * MINUTE_MS,
        )
        .expect("the automation is updated");

    // Then it runs an hour after the change
    assert_eq!(
        updated.state.next_run_at_unix_ms,
        Some(NOW + 70 * MINUTE_MS)
    );
}

#[test]
fn any_orchestrator_of_the_project_may_update_another_ones_automation() {
    // Given main's automation
    let data_dir = tempfile::tempdir().unwrap();
    let store = the_store_over(data_dir.path(), NOW);
    let mains = an_automation()
        .created_by(MAIN)
        .created_in(&store, &ada_in_project_a(), NOW);

    // When (the store is project-scoped: who asks is the tool layer's to check) it is retargeted
    let updated = store
        .update(
            &ada_in_project_a(),
            &mains.automation_id,
            AutomationPatch {
                action: Some(Action::PostMessage {
                    session_id: ORCHESTRATOR.to_string(),
                    text: "stack status?".to_string(),
                }),
                ..AutomationPatch::default()
            },
            NOW,
        )
        .expect("the automation is updated");

    // Then it keeps its creator
    assert_eq!(updated.created_by_session_id, MAIN);
    assert_eq!(updated.action.target_session_id(), ORCHESTRATOR);
}

#[test]
fn disabling_an_automation_clears_its_next_run() {
    // Given
    let data_dir = tempfile::tempdir().unwrap();
    let store = the_store_over(data_dir.path(), NOW);
    let created = an_automation().created_in(&store, &ada_in_project_a(), NOW);

    // When
    let disabled = store
        .update(
            &ada_in_project_a(),
            &created.automation_id,
            AutomationPatch {
                enabled: Some(false),
                ..AutomationPatch::default()
            },
            NOW,
        )
        .expect("the automation is disabled");

    // Then
    assert!(!disabled.enabled);
    assert_eq!(disabled.state.next_run_at_unix_ms, None);
}

#[test]
fn a_deleted_automation_is_gone_after_a_restart() {
    // Given
    let data_dir = tempfile::tempdir().unwrap();
    let store = the_store_over(data_dir.path(), NOW);
    let created = an_automation().created_in(&store, &ada_in_project_a(), NOW);

    // When
    store
        .delete(&ada_in_project_a(), &created.automation_id)
        .expect("the automation is deleted");

    // Then
    assert_eq!(
        the_store_over(data_dir.path(), NOW).list(&ada_in_project_a()),
        vec![]
    );
}

#[test]
fn deleting_an_unknown_automation_is_refused_naming_it() {
    // Given
    let data_dir = tempfile::tempdir().unwrap();
    let store = the_store_over(data_dir.path(), NOW);

    // When
    let refused = store.delete(&ada_in_project_a(), "no-such-automation");

    // Then
    assert_eq!(
        refused,
        Err(AutomationError::NotFound("no-such-automation".to_string()))
    );
}

#[test]
fn another_projects_automation_cannot_be_reached_by_its_id() {
    // Given project B's automation
    let data_dir = tempfile::tempdir().unwrap();
    let store = the_store_over(data_dir.path(), NOW);
    let bs = an_automation().created_in(&store, &ada_in_project_b(), NOW);

    // When project A names it
    let refused = store.get(&ada_in_project_a(), &bs.automation_id);

    // Then
    assert_eq!(refused, Err(AutomationError::NotFound(bs.automation_id)));
}

#[test]
fn creating_refuses_what_could_never_run() {
    // Given
    let data_dir = tempfile::tempdir().unwrap();
    let store = the_store_over(data_dir.path(), NOW);
    let cases = [
        (an_automation().named("").build(), "name"),
        (an_automation().every(30).build(), "60"),
        (
            an_automation().on_cron("every morning").build(),
            "every morning",
        ),
        (an_automation().sending_a_turn_to(CHILD, "").build(), "text"),
        (
            an_automation()
                .posting_a_message_to(CHILD, &"x".repeat(8_193))
                .build(),
            "8192",
        ),
    ];

    for (new, says) in cases {
        // When
        let refused = store.create(&ada_in_project_a(), new.clone(), NOW);

        // Then
        let message = refused
            .as_ref()
            .err()
            .map(ToString::to_string)
            .unwrap_or_default();
        assert!(
            refused.is_err() && message.contains(says),
            "{new:?}: answered {refused:?}, not a refusal saying {says:?}"
        );
    }
    assert_eq!(store.list(&ada_in_project_a()), vec![]);
}
