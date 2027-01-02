//! What holds a ready item back (`#queue-truth` 6/12).

use std::collections::BTreeMap;

use pretty_assertions::assert_eq;
use tddy_changeset_format::changeset::{QueueLimits, WorkItem, WorkQueue};
use tddy_work_queue_rules::readiness_holds::{
    evaluate_readiness, hold_signals, Hold, HoldFacts, HostFacts, ItemReadiness, CI_SLOTS_KEY,
    DISK_FLOOR_KEY, HOST_SHUTDOWN_KEY, LANE_CAP_KEY,
};

const NOW: u64 = 1_798_800_000_000;
const GIB: u64 = 1 << 30;

fn item(id: &str, needs: &[&str]) -> WorkItem {
    WorkItem {
        node_id: id.to_string(),
        needs: needs.iter().map(|n| n.to_string()).collect(),
        ..Default::default()
    }
}

fn a_queue(limits: QueueLimits, items: Vec<WorkItem>) -> WorkQueue {
    WorkQueue {
        nodes: items,
        limits: Some(limits),
        ..Default::default()
    }
}

#[test]
fn holds_never_replace_unmet_needs() {
    // Given — n2 needs n1, and the CI slots are all taken
    let queue = a_queue(
        QueueLimits {
            ci_slots: Some(0),
            ..Default::default()
        },
        vec![item("n1", &[]), item("n2", &["n1"])],
    );

    // When
    let readiness = evaluate_readiness(&queue, &HoldFacts::default(), NOW);

    // Then
    assert_eq!(
        readiness.get("n2"),
        Some(&ItemReadiness::NeedsUnmet(vec!["n1".to_string()]))
    );
    assert_eq!(
        readiness.get("n1"),
        Some(&ItemReadiness::Held(vec![Hold::CiSlots {
            used: 0,
            cap: 0
        }]))
    );
}

#[test]
fn a_queue_without_limits_holds_nothing() {
    let queue = WorkQueue {
        nodes: vec![item("n1", &[])],
        ..Default::default()
    };

    assert_eq!(
        evaluate_readiness(&queue, &HoldFacts::default(), NOW),
        BTreeMap::from([("n1".to_string(), ItemReadiness::Ready)])
    );
}

#[test]
fn a_host_below_its_floor_holds_only_the_items_that_start_there() {
    // Given
    let queue = a_queue(
        QueueLimits {
            disk_floor_bytes: Some(15 * GIB),
            ..Default::default()
        },
        vec![item("n1", &[]), item("n2", &[])],
    );
    let facts = HoldFacts {
        host_of_item: BTreeMap::from([
            ("n1".to_string(), "full-host".to_string()),
            ("n2".to_string(), "roomy-host".to_string()),
        ]),
        hosts: BTreeMap::from([
            (
                "full-host".to_string(),
                HostFacts {
                    free_disk_bytes: Some(10 * GIB),
                    shutdown_at_unix_ms: None,
                },
            ),
            (
                "roomy-host".to_string(),
                HostFacts {
                    free_disk_bytes: Some(80 * GIB),
                    shutdown_at_unix_ms: None,
                },
            ),
        ]),
        ..Default::default()
    };

    // When
    let readiness = evaluate_readiness(&queue, &facts, NOW);

    // Then
    assert_eq!(
        readiness.get("n1"),
        Some(&ItemReadiness::Held(vec![Hold::DiskFloor {
            host: "full-host".to_string(),
            free_bytes: 10 * GIB,
            floor_bytes: 15 * GIB,
        }]))
    );
    assert_eq!(readiness.get("n2"), Some(&ItemReadiness::Ready));
}

#[test]
fn hold_signals_set_each_held_kind_and_clear_the_others() {
    // When
    let writes = hold_signals(&[Hold::CiSlots { used: 2, cap: 2 }]);

    // Then — one write per kind, CI slots set, the other three cleared
    let by_key: BTreeMap<_, _> = writes
        .iter()
        .map(|w| (w.key.as_str(), w.value.as_ref().map(|v| v.text.as_str())))
        .collect();
    assert_eq!(
        by_key,
        BTreeMap::from([
            (CI_SLOTS_KEY, Some("held: CI slots 2/2")),
            (LANE_CAP_KEY, None),
            (DISK_FLOOR_KEY, None),
            (HOST_SHUTDOWN_KEY, None),
        ])
    );
}
