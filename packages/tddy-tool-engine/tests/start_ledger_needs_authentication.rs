//! A start stopped on a credential prompt is recorded with `error_kind = needs_authentication`, the
//! kind and the url, and the operator is told once (n20).
//!
//! Changeset: docs/dev/1-WIP/2026-11-30-remote-call-needs-authentication.md

use std::sync::{Arc, Mutex};
use std::time::Duration;

use futures_util::stream;
use pretty_assertions::assert_eq;
use tddy_rpc::Status;
use tddy_service::proto::session::{
    start_session_event::Event, StartNeedsAuthentication, StartSessionEvent, StartTaskStarted,
};
use tddy_tool_engine::start_ledger::{
    begin_recorded_start, StartAttention, StartLedger, StartLedgerRecord,
    StartNeedsAuthenticationRecord, StartState, ERROR_KIND_NEEDS_AUTHENTICATION,
};
use tokio::sync::mpsc;

type EventResult = Result<StartSessionEvent, Status>;

const THE_PAGE: &str = "https://coder.example.com/external-auth/github";
const THE_ADVICE: &str =
    "open the URL and link the account in Coder's external auth, then start again";

/// An operator hook that keeps the records it is told of.
#[derive(Default)]
struct ToldOperator(Mutex<Vec<StartLedgerRecord>>);

impl StartAttention for ToldOperator {
    fn needs_authentication(&self, record: &StartLedgerRecord) {
        self.0.lock().unwrap().push(record.clone());
    }
}

impl ToldOperator {
    fn told(&self) -> Vec<StartLedgerRecord> {
        self.0.lock().unwrap().clone()
    }
}

fn a_scripted_start() -> (
    mpsc::UnboundedSender<EventResult>,
    impl futures_util::Stream<Item = EventResult> + Send + Unpin + 'static,
) {
    let (tx, rx) = mpsc::unbounded_channel();
    let events = Box::pin(stream::unfold(rx, |mut rx| async move {
        rx.recv().await.map(|event| (event, rx))
    }));
    (tx, events)
}

fn send(tx: &mpsc::UnboundedSender<EventResult>, event: Event) {
    tx.send(Ok(StartSessionEvent { event: Some(event) }))
        .unwrap();
}

fn the_clone_needs_coders_external_auth() -> Event {
    Event::NeedsAuthentication(StartNeedsAuthentication {
        host: "coder target ada/remote-big".to_string(),
        kind: "coder_external_auth".to_string(),
        url: THE_PAGE.to_string(),
        advice: THE_ADVICE.to_string(),
    })
}

async fn ended(ledger: &StartLedger, start_id: &str) -> StartLedgerRecord {
    let deadline = tokio::time::Instant::now() + Duration::from_secs(5);
    loop {
        if let Ok(record) = ledger.read(start_id) {
            if record.state != StartState::Running {
                return record;
            }
        }
        assert!(
            tokio::time::Instant::now() < deadline,
            "the start never ended"
        );
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

#[tokio::test]
async fn a_start_stopped_on_a_credential_prompt_is_recorded_needing_authentication_and_told() {
    // Given a begun start in a ledger that tells the operator
    let dir = tempfile::tempdir().unwrap();
    let operator = Arc::new(ToldOperator::default());
    let ledger = StartLedger::in_session_dir(dir.path()).with_attention(operator.clone());
    let (tx, events) = a_scripted_start();
    send(
        &tx,
        Event::Started(StartTaskStarted {
            task_id: "task-1".to_string(),
            daemon_instance_id: "host-a".to_string(),
        }),
    );
    let handle = begin_recorded_start(ledger.clone(), events).await.unwrap();

    // When its clone stops on Coder's external auth, and the start fails its precondition
    send(&tx, the_clone_needs_coders_external_auth());
    tx.send(Err(Status::failed_precondition(format!(
        "coder target ada/remote-big needs authentication at {THE_PAGE}: {THE_ADVICE}"
    ))))
    .unwrap();

    // Then the record is failed with the error kind, the prompt's kind and its url
    let record = ended(&ledger, &handle.start_id).await;
    assert_eq!(record.state, StartState::Failed);
    assert_eq!(
        (
            record.error_kind.as_deref(),
            record.needs_authentication.clone()
        ),
        (
            Some(ERROR_KIND_NEEDS_AUTHENTICATION),
            Some(StartNeedsAuthenticationRecord {
                host: "coder target ada/remote-big".to_string(),
                kind: "coder_external_auth".to_string(),
                url: Some(THE_PAGE.to_string()),
                advice: THE_ADVICE.to_string(),
            })
        )
    );
    // And the operator was told of that record, once
    assert_eq!(operator.told(), vec![record]);
}

#[tokio::test]
async fn a_start_failing_for_another_reason_has_no_error_kind_and_tells_no_one() {
    // Given
    let dir = tempfile::tempdir().unwrap();
    let operator = Arc::new(ToldOperator::default());
    let ledger = StartLedger::in_session_dir(dir.path()).with_attention(operator.clone());
    let (tx, events) = a_scripted_start();
    send(
        &tx,
        Event::Started(StartTaskStarted {
            task_id: "task-1".to_string(),
            daemon_instance_id: "host-a".to_string(),
        }),
    );
    let handle = begin_recorded_start(ledger.clone(), events).await.unwrap();

    // When
    tx.send(Err(Status::internal(
        "git clone failed: repository not found",
    )))
    .unwrap();

    // Then
    let record = ended(&ledger, &handle.start_id).await;
    assert_eq!(
        (record.state, record.error_kind, record.needs_authentication),
        (StartState::Failed, None, None)
    );
    assert_eq!(operator.told(), vec![]);
}
