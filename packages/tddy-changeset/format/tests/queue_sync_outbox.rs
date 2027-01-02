//! The outbox file's record: what a daemon keeps of the item state waiting for another daemon's
//! queue (`#queue-truth` 4/12).

use pretty_assertions::assert_eq;
use tddy_changeset_format::changeset::BadgeTone;
use tddy_changeset_format::queue_sync_outbox::{
    parse_outbox, render_outbox, PendingSignalValue, PendingSignalWrite, PendingSyncBatch,
    QueueSyncOutboxRecord,
};

fn a_record_with_a_set_and_a_cleared_signal() -> QueueSyncOutboxRecord {
    QueueSyncOutboxRecord {
        next_sequence: 8,
        pending: vec![PendingSyncBatch {
            queue_daemon_instance_id: "host-a".to_string(),
            origin_daemon_instance_id: "host-b".to_string(),
            sequence: 7,
            source: "session-lifecycle".to_string(),
            queue_owner_session_id: "orchestrator".to_string(),
            item_id: "n4".to_string(),
            writes: vec![
                PendingSignalWrite {
                    key: "session.lifecycle".to_string(),
                    value: Some(PendingSignalValue {
                        text: "waiting\ton a \"question\"\nnow".to_string(),
                        tone: BadgeTone::Warning,
                    }),
                },
                PendingSignalWrite {
                    key: "pr.checks".to_string(),
                    value: None,
                },
            ],
        }],
    }
}

#[test]
fn a_record_reads_back_as_written() {
    // Given
    let record = a_record_with_a_set_and_a_cleared_signal();

    // When
    let text = render_outbox(&record).unwrap();

    // Then
    assert_eq!(parse_outbox(&text), Ok(record));
}

#[test]
fn an_empty_record_starts_at_the_first_sequence() {
    assert_eq!(
        parse_outbox(r#"{"next_sequence":1}"#),
        Ok(QueueSyncOutboxRecord::default())
    );
}

#[test]
fn a_file_that_does_not_read_is_an_error_not_an_empty_outbox() {
    for corrupt in [
        "",
        "not json",
        r#"{"next_sequence":"two"}"#,
        r#"{"next_sequence":1,"pending":[{"queue_daemon_instance_id":"a"}]}"#,
        r#"{"next_sequence":1,"surprise":true}"#,
    ] {
        assert!(parse_outbox(corrupt).is_err(), "{corrupt:?} must not read");
    }
}
