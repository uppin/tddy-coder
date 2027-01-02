//! `#queue-truth` 12/12: what the queue keeps of its trunk, and what it makes of it.

use std::collections::BTreeSet;

use pretty_assertions::assert_eq;
use tddy_changeset_format::changeset::{
    AssignedPr, BadgeTone, ItemSignal, TrunkChecks, TrunkState, WorkItem, WorkQueue,
};
use tddy_work_queue_rules::readiness_holds::{
    evaluate_readiness, hold_texts, Hold, HoldFacts, ItemReadiness, TRUNK_RED_KEY,
};
use tddy_work_queue_rules::schedule::TrunkVerdict;
use tddy_work_queue_rules::trunk_state::{
    next_trunk, trunk_signals, trunk_verdict, TRUNK_BEHIND_KEY,
};

const NOW: u64 = 1_798_800_000_000;

fn red(failing: &[&str]) -> TrunkChecks {
    TrunkChecks::Red {
        failing: failing.iter().map(|name| name.to_string()).collect(),
    }
}

fn an_item_with_an_open_pr(id: &str) -> WorkItem {
    WorkItem {
        node_id: id.to_string(),
        pr: Some(AssignedPr {
            number: 7,
            url: "https://github.com/uppin/tddy-coder/pull/7".to_string(),
            head_branch: format!("feature/{id}"),
        }),
        ..Default::default()
    }
}

fn a_signal(key: &str, text: &str) -> ItemSignal {
    ItemSignal {
        key: key.to_string(),
        text: text.to_string(),
        tone: BadgeTone::Info,
        source: "test".to_string(),
        since_unix_ms: 1,
    }
}

#[test]
fn a_reading_that_repeats_the_kept_trunk_is_that_trunk() {
    // Given
    let kept = next_trunk(None, "master", "aaa", &TrunkChecks::Green, NOW);

    // When
    let again = next_trunk(
        Some(&kept),
        "master",
        "aaa",
        &TrunkChecks::Green,
        NOW + 5_000,
    );

    // Then
    assert_eq!(again, kept);
}

#[test]
fn a_trunk_keeps_the_moment_it_turned_red_through_tips_that_stay_red() {
    // Given
    let turned_red = next_trunk(None, "master", "aaa", &red(&["Rust tests"]), NOW);

    // When
    let still_red = next_trunk(
        Some(&turned_red),
        "master",
        "bbb",
        &red(&["Rust lint"]),
        NOW + 60_000,
    );
    let mended = next_trunk(
        Some(&still_red),
        "master",
        "ccc",
        &TrunkChecks::Green,
        NOW + 90_000,
    );

    // Then
    assert_eq!(
        (
            still_red.red_since_unix_ms,
            still_red.observed_at_unix_ms,
            mended.red_since_unix_ms
        ),
        (Some(NOW), NOW + 60_000, None)
    );
}

#[test]
fn a_trunk_never_read_is_unknown_and_a_red_one_says_since_when() {
    let kept = TrunkState {
        branch: "master".to_string(),
        tip_sha: "aaa".to_string(),
        checks: red(&["Rust tests"]),
        red_since_unix_ms: Some(NOW),
        observed_at_unix_ms: NOW + 1,
    };

    assert_eq!(
        (trunk_verdict(None), trunk_verdict(Some(&kept))),
        (
            TrunkVerdict::Unknown,
            TrunkVerdict::Red {
                since_unix_ms: NOW,
                failing: vec!["Rust tests".to_string()]
            }
        )
    );
}

#[test]
fn only_an_item_with_an_open_pr_is_held_by_a_red_trunk_or_marked_behind() {
    // Given
    let trunk = next_trunk(None, "master", "aaa", &red(&["Rust tests"]), NOW);
    let behind = BTreeSet::from(["n1".to_string(), "n2".to_string()]);
    let planned = WorkItem {
        node_id: "n2".to_string(),
        ..Default::default()
    };
    let merged = WorkItem {
        signals: vec![a_signal("pr.state", "merged")],
        ..an_item_with_an_open_pr("n3")
    };

    // When
    let texts = |item: &WorkItem| -> Vec<(String, Option<String>)> {
        trunk_signals(item, &trunk, &behind)
            .into_iter()
            .map(|write| (write.key, write.value.map(|value| value.text)))
            .collect()
    };

    // Then
    assert_eq!(
        texts(&an_item_with_an_open_pr("n1")),
        vec![
            (
                TRUNK_RED_KEY.to_string(),
                Some("trunk red: Rust tests".to_string())
            ),
            (
                TRUNK_BEHIND_KEY.to_string(),
                Some("behind master".to_string())
            ),
        ]
    );
    let cleared = vec![
        (TRUNK_RED_KEY.to_string(), None),
        (TRUNK_BEHIND_KEY.to_string(), None),
    ];
    assert_eq!(
        (texts(&planned), texts(&merged)),
        (cleared.clone(), cleared)
    );
}

#[test]
fn a_red_trunk_holds_an_item_with_an_open_pr_and_shows_it_among_its_holds() {
    // Given
    let mut queue = WorkQueue {
        version: 1,
        nodes: vec![
            an_item_with_an_open_pr("n1"),
            WorkItem {
                node_id: "n2".to_string(),
                ..Default::default()
            },
        ],
        ..Default::default()
    };
    queue.trunk = Some(next_trunk(
        None,
        "master",
        "aaa",
        &red(&["Rust tests"]),
        NOW,
    ));

    // When
    let readiness = evaluate_readiness(&queue, &HoldFacts::default(), NOW);

    // Then
    assert_eq!(
        (readiness.get("n1"), readiness.get("n2")),
        (
            Some(&ItemReadiness::Held(vec![Hold::TrunkRed {
                since_unix_ms: NOW
            }])),
            Some(&ItemReadiness::Ready)
        )
    );
    let held = WorkItem {
        signals: vec![a_signal(TRUNK_RED_KEY, "trunk red: Rust tests")],
        ..an_item_with_an_open_pr("n1")
    };
    assert_eq!(hold_texts(&held), vec!["trunk red: Rust tests".to_string()]);
}
