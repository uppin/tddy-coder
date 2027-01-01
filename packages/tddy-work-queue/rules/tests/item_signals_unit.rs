//! A work item's daemon-set signals and the queue's change log (`#queue-truth` 1/12).

use pretty_assertions::assert_eq;
use tddy_changeset_format::changeset::{
    BadgeTone, ItemSignal, WorkItem, WorkItemBadge, WorkQueue, MAX_RECENT_QUEUE_CHANGES,
};
use tddy_work_queue_rules::item_signals::{
    apply_signal_writes, lifecycle_signal, wakes_the_owner, SessionLifecycle, SignalRefusal,
    SignalValue, SignalWrite, MAX_SIGNAL_TEXT_CHARS,
};

const NOW: u64 = 1_798_800_000_000;

fn a_queue_at_revision(revision: u64, item: WorkItem) -> WorkQueue {
    WorkQueue {
        version: 1,
        nodes: vec![item],
        revision,
        ..Default::default()
    }
}

fn an_item(id: &str) -> WorkItem {
    WorkItem {
        node_id: id.to_string(),
        ..WorkItem::default()
    }
}

fn set(key: &str, text: &str, tone: BadgeTone) -> SignalWrite {
    SignalWrite {
        key: key.to_string(),
        value: Some(SignalValue {
            text: text.to_string(),
            tone,
        }),
    }
}

fn clear(key: &str) -> SignalWrite {
    SignalWrite {
        key: key.to_string(),
        value: None,
    }
}

#[test]
fn a_new_signal_is_set_and_recorded_as_a_change_at_the_next_revision() {
    // Given
    let mut queue = a_queue_at_revision(7, an_item("n1"));

    // When
    let changes = apply_signal_writes(
        &mut queue,
        "n1",
        &[set("pr.checks", "checks failing", BadgeTone::Danger)],
        "github",
        NOW,
    )
    .unwrap();

    // Then
    assert_eq!(
        queue.nodes[0].signals,
        vec![ItemSignal {
            key: "pr.checks".to_string(),
            text: "checks failing".to_string(),
            tone: BadgeTone::Danger,
            source: "github".to_string(),
            since_unix_ms: NOW,
        }]
    );
    assert_eq!(changes.len(), 1);
    assert_eq!(
        (
            changes[0].revision,
            changes[0].before.as_deref(),
            changes[0].after.as_deref()
        ),
        (8, None, Some("checks failing"))
    );
    assert_eq!(queue.changes, changes);
}

#[test]
fn signals_and_badges_are_separate_sets() {
    // Given
    let badge = WorkItemBadge {
        key: "pr.checks".to_string(),
        text: "the agent's own note".to_string(),
        tone: BadgeTone::Info,
    };
    let mut queue = a_queue_at_revision(
        1,
        WorkItem {
            badges: vec![badge.clone()],
            ..an_item("n1")
        },
    );

    // When
    apply_signal_writes(
        &mut queue,
        "n1",
        &[set("pr.checks", "checks passing", BadgeTone::Success)],
        "github",
        NOW,
    )
    .unwrap();
    apply_signal_writes(&mut queue, "n1", &[clear("pr.checks")], "github", NOW + 1).unwrap();

    // Then
    assert_eq!(
        queue.nodes[0].badges,
        vec![badge],
        "badges are never touched"
    );
    assert!(queue.nodes[0].signals.is_empty());
    assert_eq!(
        queue
            .changes
            .last()
            .map(|c| (c.before.clone(), c.after.clone())),
        Some((Some("checks passing".to_string()), None)),
        "a clear is a change to nothing"
    );
}

#[test]
fn a_write_that_leaves_a_signal_as_it_was_is_no_change() {
    // Given
    let mut queue = a_queue_at_revision(1, an_item("n1"));
    let write = set("session.lifecycle", "running", BadgeTone::Info);
    apply_signal_writes(
        &mut queue,
        "n1",
        std::slice::from_ref(&write),
        "session-lifecycle",
        NOW,
    )
    .unwrap();
    let before = queue.clone();

    // When
    let changes =
        apply_signal_writes(&mut queue, "n1", &[write], "session-lifecycle", NOW + 5).unwrap();

    // Then
    assert!(changes.is_empty());
    assert_eq!(queue, before, "not even `since` moves");
}

#[test]
fn the_change_log_keeps_only_the_most_recent_changes() {
    // Given
    let mut queue = a_queue_at_revision(1, an_item("n1"));

    // When
    for i in 0..(MAX_RECENT_QUEUE_CHANGES + 5) {
        apply_signal_writes(
            &mut queue,
            "n1",
            &[set("worktree.size", &format!("{i} MiB"), BadgeTone::Info)],
            "worktree",
            NOW + i as u64,
        )
        .unwrap();
    }

    // Then
    assert_eq!(queue.changes.len(), MAX_RECENT_QUEUE_CHANGES);
    assert_eq!(
        queue.changes[0].after.as_deref(),
        Some("5 MiB"),
        "the oldest went first"
    );
    assert_eq!(
        queue.changes.last().unwrap().after.as_deref(),
        Some(format!("{} MiB", MAX_RECENT_QUEUE_CHANGES + 4).as_str())
    );
}

#[test]
fn an_over_long_text_is_refused_never_truncated() {
    // Given
    let mut queue = a_queue_at_revision(1, an_item("n1"));
    let before = queue.clone();
    let too_long = "x".repeat(MAX_SIGNAL_TEXT_CHARS + 1);

    // When
    let refused = apply_signal_writes(
        &mut queue,
        "n1",
        &[
            set("report.status", "fine", BadgeTone::Info),
            set("report.note", &too_long, BadgeTone::Info),
        ],
        "report",
        NOW,
    );

    // Then
    assert_eq!(
        refused,
        Err(SignalRefusal::TextTooLong {
            key: "report.note".to_string(),
            chars: MAX_SIGNAL_TEXT_CHARS + 1
        })
    );
    assert_eq!(queue, before, "a refused batch changes nothing");
}

#[test]
fn a_write_to_an_item_the_queue_does_not_hold_is_refused() {
    let mut queue = a_queue_at_revision(1, an_item("n1"));

    let refused = apply_signal_writes(
        &mut queue,
        "n9",
        &[set("session.lifecycle", "running", BadgeTone::Info)],
        "session-lifecycle",
        NOW,
    );

    assert_eq!(
        refused,
        Err(SignalRefusal::UnknownItem {
            item_id: "n9".to_string()
        })
    );
}

#[test]
fn warnings_and_dangers_wake_the_owner_and_nothing_else_does() {
    assert_eq!(
        [
            Some(BadgeTone::Info),
            Some(BadgeTone::Success),
            Some(BadgeTone::Warning),
            Some(BadgeTone::Danger),
            None,
        ]
        .iter()
        .map(|tone| wakes_the_owner(tone.as_ref()))
        .collect::<Vec<_>>(),
        vec![false, false, true, true, false]
    );
}

#[test]
fn a_sessions_lifecycle_reads_as_a_lifecycle_signal() {
    let read = |lifecycle: SessionLifecycle| {
        let write = lifecycle_signal(&lifecycle);
        assert_eq!(write.key, "session.lifecycle");
        write.value.map(|v| (v.text, v.tone))
    };

    assert_eq!(
        vec![
            read(SessionLifecycle::WaitingOnPermission),
            read(SessionLifecycle::WaitingOnQuestion),
            read(SessionLifecycle::IdleAfterTurn),
            read(SessionLifecycle::Running),
            read(SessionLifecycle::Ended {
                outcome: "completed".to_string(),
                failed: false
            }),
            read(SessionLifecycle::Ended {
                outcome: "exited with status 1".to_string(),
                failed: true
            }),
        ],
        vec![
            Some((
                "waiting on a permission prompt".to_string(),
                BadgeTone::Warning
            )),
            Some(("waiting on a question".to_string(), BadgeTone::Warning)),
            Some(("idle after its turn".to_string(), BadgeTone::Info)),
            Some(("running".to_string(), BadgeTone::Info)),
            Some(("ended (completed)".to_string(), BadgeTone::Info)),
            Some((
                "ended (exited with status 1)".to_string(),
                BadgeTone::Danger
            )),
        ]
    );
}
