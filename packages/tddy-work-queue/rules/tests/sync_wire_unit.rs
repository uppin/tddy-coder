//! The item-state call's wire form (`#queue-truth` 4/12).

use pretty_assertions::assert_eq;
use tddy_work_queue_rules::item_signals::{lifecycle_signal, SessionLifecycle, SignalWrite};
use tddy_work_queue_rules::sync_wire::{
    decode_ack, decode_call, encode_ack, encode_call, is_queue_sync_tool, item_id_of_session,
    session_of_item_id, ItemSignalsAck, ItemSignalsCall, SignalWriteCall, APPLY_ITEM_SIGNALS,
};

#[test]
fn a_write_survives_the_wire_both_ways() {
    // Given — one set and one cleared
    let writes = vec![
        lifecycle_signal(&SessionLifecycle::WaitingOnQuestion),
        SignalWrite {
            key: "pr.checks".to_string(),
            value: None,
        },
    ];

    // When
    let on_the_wire: Vec<SignalWriteCall> = writes.iter().map(SignalWriteCall::from).collect();
    let text = serde_json::to_string(&on_the_wire).unwrap();
    let back: Vec<SignalWriteCall> = serde_json::from_str(&text).unwrap();

    // Then
    assert_eq!(
        back.into_iter().map(SignalWrite::from).collect::<Vec<_>>(),
        writes
    );
}

#[test]
fn a_call_reads_back_as_sent_and_refuses_a_field_it_does_not_know() {
    // Given
    let call = ItemSignalsCall {
        github_user: "ada".to_string(),
        queue_owner_session_id: "orchestrator".to_string(),
        item_id: item_id_of_session("child"),
        source: "session-lifecycle".to_string(),
        origin_daemon_instance_id: "host-b".to_string(),
        sequence: 3,
        writes: vec![SignalWriteCall::from(&lifecycle_signal(
            &SessionLifecycle::Running,
        ))],
    };
    let text = encode_call(&call).unwrap();

    // Then
    assert_eq!(decode_call(&text), Ok(call));
    let surprise = text.replacen('{', r#"{"surprise":1,"#, 1);
    assert!(decode_call(&surprise).is_err());
    assert!(decode_call("").is_err());
}

#[test]
fn an_answer_reads_back_as_sent() {
    let ack = ItemSignalsAck { applied: 2 };

    assert_eq!(decode_ack(&encode_ack(&ack).unwrap()), Ok(ack));
    assert!(decode_ack("{}").is_err());
}

#[test]
fn an_item_is_named_by_its_session_and_the_name_reads_back() {
    assert_eq!(item_id_of_session("s-1"), "session:s-1");
    assert_eq!(session_of_item_id("session:s-1"), Some("s-1"));
    assert_eq!(session_of_item_id("n4"), None);
}

#[test]
fn only_the_item_state_call_is_a_queue_sync_tool() {
    assert!(is_queue_sync_tool(APPLY_ITEM_SIGNALS));
    assert!(!is_queue_sync_tool("tddy.relay.SessionNotifications"));
    assert!(!is_queue_sync_tool("git_status"));
}

#[test]
fn an_answer_reads_back_as_sent() {
    let ack = ItemSignalsAck { applied: 2 };

    assert_eq!(decode_ack(&encode_ack(&ack).unwrap()), Ok(ack));
    assert!(decode_ack("{}").is_err());
}
