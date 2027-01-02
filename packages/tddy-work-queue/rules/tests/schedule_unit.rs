//! Armed merges and propagations, evaluated (`#workqueue` 13/14).

use pretty_assertions::assert_eq;
use tddy_changeset_format::changeset::{Schedule, ScheduleKind};
use tddy_work_queue_rules::schedule::{
    evaluate, schedule_wave, ChecksVerdict, ConditionState, ReviewVerdict, ScheduleSnapshot,
    WorktreeVerdict,
};

fn a_merge(skip_review: bool) -> Schedule {
    Schedule {
        item_id: "n2".to_string(),
        kind: ScheduleKind::Merge { skip_review },
        armed_at: "2026-11-22T12:00:00Z".to_string(),
        armed_by: "octocat".to_string(),
        merge_method: None,
    }
}

fn a_propagation() -> Schedule {
    Schedule {
        item_id: "n2".to_string(),
        kind: ScheduleKind::Propagate,
        armed_at: "2026-11-22T12:00:00Z".to_string(),
        armed_by: "octocat".to_string(),
        merge_method: None,
    }
}

/// Everything a merge needs, met.
fn all_met() -> ScheduleSnapshot {
    ScheduleSnapshot {
        base_is_trunk: true,
        inbox_clean: 0,
        inbox_conflicting: 0,
        own_checks: ChecksVerdict::Green,
        base_checks: ChecksVerdict::Green,
        review: ReviewVerdict::Approved,
        worktree: WorktreeVerdict::Clean,
    }
}

fn state_of(schedule: &Schedule, snapshot: &ScheduleSnapshot, condition: &str) -> ConditionState {
    evaluate(schedule, snapshot)
        .conditions
        .into_iter()
        .find(|c| c.name == condition)
        .unwrap_or_else(|| panic!("a {condition} condition"))
        .state
}

#[test]
fn a_merge_on_an_item_based_on_an_open_item_waits_on_order() {
    let snapshot = ScheduleSnapshot {
        base_is_trunk: false,
        ..all_met()
    };
    assert_eq!(
        state_of(&a_merge(false), &snapshot, "order"),
        ConditionState::Waiting
    );
}

#[test]
fn a_clean_inbox_entry_makes_current_wait_and_a_predicted_conflict_blocks_it() {
    let clean = ScheduleSnapshot {
        inbox_clean: 1,
        ..all_met()
    };
    let conflicting = ScheduleSnapshot {
        inbox_clean: 1,
        inbox_conflicting: 1,
        ..all_met()
    };
    assert_eq!(
        (
            state_of(&a_merge(false), &clean, "current"),
            state_of(&a_merge(false), &conflicting, "current"),
        ),
        (ConditionState::Waiting, ConditionState::Blocked)
    );
}

#[test]
fn a_propagations_checks_condition_reads_the_bases_ci() {
    // Given — the item's own CI failed, the base's is green, and there is something to take
    let snapshot = ScheduleSnapshot {
        inbox_clean: 1,
        own_checks: ChecksVerdict::Failed,
        base_checks: ChecksVerdict::Green,
        ..all_met()
    };

    // Then
    assert_eq!(
        state_of(&a_propagation(), &snapshot, "checks"),
        ConditionState::Met
    );
}

#[test]
fn a_change_request_blocks_review_even_with_skip_review() {
    let snapshot = ScheduleSnapshot {
        review: ReviewVerdict::ChangesRequested,
        ..all_met()
    };
    assert_eq!(
        state_of(&a_merge(true), &snapshot, "review"),
        ConditionState::Blocked
    );
}

#[test]
fn a_dirty_or_unpushed_worktree_blocks_propagation() {
    let dirty = ScheduleSnapshot {
        inbox_clean: 1,
        worktree: WorktreeVerdict::Dirty,
        ..all_met()
    };
    let unpushed = ScheduleSnapshot {
        inbox_clean: 1,
        worktree: WorktreeVerdict::Unpushed,
        ..all_met()
    };
    assert_eq!(
        (
            state_of(&a_propagation(), &dirty, "worktree"),
            state_of(&a_propagation(), &unpushed, "worktree"),
        ),
        (ConditionState::Blocked, ConditionState::Blocked)
    );
}

#[test]
fn the_status_is_the_worst_condition_and_held_up_on_prefers_blocked() {
    // Given — order waits (first), review is blocked (later)
    let snapshot = ScheduleSnapshot {
        base_is_trunk: false,
        review: ReviewVerdict::ChangesRequested,
        ..all_met()
    };

    // When
    let view = evaluate(&a_merge(false), &snapshot);

    // Then
    assert_eq!(
        (view.status, view.held_up_on),
        (ConditionState::Blocked, Some("review"))
    );
}

#[test]
fn a_fully_met_merge_is_ready_with_its_conditions_in_render_order() {
    // When
    let view = evaluate(&a_merge(false), &all_met());

    // Then
    assert_eq!(
        (
            view.status,
            view.held_up_on,
            view.conditions.iter().map(|c| c.name).collect::<Vec<_>>()
        ),
        (
            ConditionState::Met,
            None,
            vec!["order", "current", "checks", "review"]
        )
    );
}

#[test]
fn arming_a_wave_arms_a_merge_for_each_open_prd_item_bottom_up() {
    // When — n3 has no open PR
    let armed = schedule_wave(
        &[
            ("n1".to_string(), true),
            ("n3".to_string(), false),
            ("n2".to_string(), true),
        ],
        false,
        "octocat",
    );

    // Then
    assert_eq!(
        armed
            .iter()
            .map(|s| (s.item_id.as_str(), s.kind.clone(), s.armed_at.as_str()))
            .collect::<Vec<_>>(),
        vec![
            ("n1", ScheduleKind::Merge { skip_review: false }, ""),
            ("n2", ScheduleKind::Merge { skip_review: false }, ""),
        ]
    );
}

// ── `#queue-truth` 2/12: the merge method of an armed merge ───────────────────────────────────

fn a_queue_with(item_id: &str) -> tddy_changeset_format::changeset::WorkQueue {
    tddy_changeset_format::changeset::WorkQueue {
        version: 1,
        nodes: vec![tddy_changeset_format::changeset::WorkItem {
            node_id: item_id.to_string(),
            ..Default::default()
        }],
        ..Default::default()
    }
}

#[test]
fn an_armed_merge_keeps_its_method_until_it_fires() {
    use tddy_changeset_format::changeset::MergeMethod;
    use tddy_work_queue_rules::schedule::{arm_merge, merge_method_of};

    // Given
    let mut queue = a_queue_with("n2");

    // When
    arm_merge(
        &mut queue,
        "n2",
        false,
        MergeMethod::Rebase,
        "2027-01-01T12:00:00Z",
        "octocat",
    )
    .unwrap();

    // Then
    let stored = &queue.schedules[0];
    assert_eq!(
        (
            stored.kind.clone(),
            stored.merge_method,
            merge_method_of(stored)
        ),
        (
            ScheduleKind::Merge { skip_review: false },
            Some(MergeMethod::Rebase),
            MergeMethod::Rebase
        )
    );
}

#[test]
fn a_merge_armed_before_methods_were_recorded_squashes() {
    use tddy_changeset_format::changeset::MergeMethod;
    use tddy_work_queue_rules::schedule::merge_method_of;

    // Given — a schedule as a queue written before `#queue-truth` 2/12 stores it
    let stored: Schedule = serde_json::from_str(
        r#"{"item_id":"n2","kind":{"kind":"merge","skip_review":false},"armed_at":"2026-11-22T12:00:00Z","armed_by":"octocat"}"#,
    )
    .unwrap();

    // Then
    assert_eq!(
        (stored.merge_method, merge_method_of(&stored)),
        (None, MergeMethod::Squash)
    );
}

#[test]
fn an_armed_merge_waits_while_the_trunk_is_red() {
    // `#queue-truth` 12/12: everything else met, master red.
    use tddy_work_queue_rules::schedule::{evaluate_with_trunk, TrunkVerdict, TRUNK_CONDITION};

    let red = TrunkVerdict::Red {
        since_unix_ms: 1_798_800_000_000,
        failing: vec!["Rust tests".to_string()],
    };
    let view = evaluate_with_trunk(&a_merge(false), &all_met(), &red);

    assert_eq!(view.status, ConditionState::Blocked);
    assert_eq!(view.held_up_on, Some(TRUNK_CONDITION));
    let trunk = view
        .conditions
        .iter()
        .find(|c| c.name == TRUNK_CONDITION)
        .expect("a trunk condition");
    assert!(trunk.detail.contains("Rust tests"), "{}", trunk.detail);
    assert_eq!(
        evaluate_with_trunk(&a_merge(false), &all_met(), &TrunkVerdict::Green).status,
        ConditionState::Met
    );
}

#[test]
fn an_armed_merge_waits_on_a_trunk_not_read_yet_and_a_running_one_and_a_propagation_does_not() {
    // `#queue-truth` 12/12: no merge goes through on a trunk nobody has looked at.
    use tddy_work_queue_rules::schedule::{evaluate_with_trunk, TrunkVerdict, TRUNK_CONDITION};

    // When
    let unread = evaluate_with_trunk(&a_merge(false), &all_met(), &TrunkVerdict::Unknown);
    let running = evaluate_with_trunk(&a_merge(false), &all_met(), &TrunkVerdict::Running);
    // A propagation is met once there is something to take; the trunk is not its condition.
    let something_to_take = ScheduleSnapshot {
        inbox_clean: 1,
        ..all_met()
    };
    let propagation =
        evaluate_with_trunk(&a_propagation(), &something_to_take, &TrunkVerdict::Unknown);

    // Then
    let trunk_detail = |view: &tddy_work_queue_rules::schedule::ScheduleView| {
        view.conditions
            .iter()
            .find(|c| c.name == TRUNK_CONDITION)
            .map(|c| c.detail.clone())
    };
    assert_eq!(
        (unread.status, unread.held_up_on, trunk_detail(&unread)),
        (
            ConditionState::Waiting,
            Some(TRUNK_CONDITION),
            Some("trunk not read yet".to_string())
        )
    );
    assert_eq!(
        (
            running.status,
            propagation.status,
            trunk_detail(&propagation)
        ),
        (ConditionState::Waiting, ConditionState::Met, None)
    );
}
