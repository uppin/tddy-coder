//! Confirming a forwarded project-home caller at its owner (`#deaf-peer` 3/5). Every daemon here is
//! an in-memory [`SessionsAsker`] answer; time is paused, so deadlines pass without waiting.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use tddy_rpc::{Code, RequestMetadata, RequestTransport, Status};
use tddy_service_interface::proto::session::{ListSessionsResponse, SessionEntry};

use super::{confirm_home_caller, confirmation_deadline, forwarding_daemon, SessionsAsker};

const THE_CALLER: &str = "01a20f10-4a30-7df1-8c63-d12aec760d68";
const ITS_OWNER: &str = "mantas-mac";
const A_SILENT_PEER: &str = "remote-big";
const ANOTHER_PEER: &str = "rpi5";
const THE_PROJECT: &str = "tddy-coder";
const THE_FORWARD_TIMEOUT: Duration = Duration::from_secs(30);

/// What one daemon does when asked for its sessions.
#[derive(Clone)]
enum Answer {
    /// Lists these `(session id, the daemon the row names)` rows, each a project-home session.
    Lists(Vec<(&'static str, &'static str)>),
    /// Never answers.
    Silent,
}

/// The daemons of a common room, as the confirmation sees them; records who was asked, in order.
struct ACommonRoom {
    answers: HashMap<&'static str, Answer>,
    asked: Mutex<Vec<String>>,
}

impl ACommonRoom {
    fn with(answers: &[(&'static str, Answer)]) -> Arc<Self> {
        Arc::new(Self {
            answers: answers.iter().cloned().collect(),
            asked: Mutex::new(Vec::new()),
        })
    }

    fn peers(&self) -> Vec<String> {
        let mut peers: Vec<String> = self.answers.keys().map(|p| p.to_string()).collect();
        peers.sort();
        peers
    }

    fn asked(&self) -> Vec<String> {
        self.asked.lock().unwrap().clone()
    }
}

fn a_home_row(session_id: &str, daemon: &str) -> SessionEntry {
    SessionEntry {
        session_id: session_id.to_string(),
        daemon_instance_id: daemon.to_string(),
        project_id: THE_PROJECT.to_string(),
        session_role: "orchestrator".to_string(),
        ..Default::default()
    }
}

#[async_trait::async_trait]
impl SessionsAsker for ACommonRoom {
    async fn list_sessions(&self, peer: &str) -> Result<Option<ListSessionsResponse>, Status> {
        self.asked.lock().unwrap().push(peer.to_string());
        match self.answers.get(peer).cloned() {
            Some(Answer::Lists(rows)) => Ok(Some(ListSessionsResponse {
                sessions: rows.iter().map(|(s, d)| a_home_row(s, d)).collect(),
                ..Default::default()
            })),
            Some(Answer::Silent) => std::future::pending().await,
            None => Err(Status::unavailable(format!("no such daemon {peer}"))),
        }
    }
}

#[tokio::test(start_paused = true)]
async fn the_forwarding_daemon_is_asked_first_and_alone_when_it_confirms_the_caller() {
    // Given the caller's owner forwarded the call, and another peer never answers
    let room = ACommonRoom::with(&[
        (ITS_OWNER, Answer::Lists(vec![(THE_CALLER, ITS_OWNER)])),
        (A_SILENT_PEER, Answer::Silent),
    ]);

    // When the caller is confirmed
    let confirmed = confirm_home_caller(
        room.clone(),
        THE_CALLER,
        Some(ITS_OWNER),
        &room.peers(),
        confirmation_deadline(THE_FORWARD_TIMEOUT),
    )
    .await
    .expect("the owner confirms its own session");

    // Then only the forwarding daemon was asked, and its row is believed
    assert_eq!(room.asked(), vec![ITS_OWNER.to_string()]);
    assert_eq!(confirmed.owner, ITS_OWNER);
    assert_eq!(confirmed.project_id, THE_PROJECT);
}

#[tokio::test(start_paused = true)]
async fn a_silent_peer_does_not_delay_the_confirmation_another_peer_gives() {
    // Given no forwarding daemon is known, one peer never answers and the owner does
    let room = ACommonRoom::with(&[
        (A_SILENT_PEER, Answer::Silent),
        (ITS_OWNER, Answer::Lists(vec![(THE_CALLER, ITS_OWNER)])),
    ]);
    let started = tokio::time::Instant::now();

    // When the caller is confirmed
    let confirmed = confirm_home_caller(
        room.clone(),
        THE_CALLER,
        None,
        &room.peers(),
        confirmation_deadline(THE_FORWARD_TIMEOUT),
    )
    .await
    .expect("the owner confirms while the silent peer is still silent");

    // Then the owner's answer wins at once, without waiting the silent peer out
    assert_eq!(confirmed.owner, ITS_OWNER);
    assert_eq!(started.elapsed(), Duration::ZERO);
}

#[tokio::test(start_paused = true)]
async fn confirmation_gives_up_at_half_the_forward_deadline_and_names_the_daemons_that_did_not_answer(
) {
    // Given every daemon asked stays silent
    let room = ACommonRoom::with(&[
        (A_SILENT_PEER, Answer::Silent),
        (ANOTHER_PEER, Answer::Silent),
    ]);
    let started = tokio::time::Instant::now();

    // When the caller is confirmed
    let refused = confirm_home_caller(
        room.clone(),
        THE_CALLER,
        None,
        &room.peers(),
        confirmation_deadline(THE_FORWARD_TIMEOUT),
    )
    .await
    .expect_err("nobody confirmed");

    // Then it gave up at fifteen seconds — before the caller's thirty — naming both silent daemons
    assert_eq!(started.elapsed(), Duration::from_secs(15));
    assert_eq!(refused.code, Code::PermissionDenied);
    assert!(
        refused.message.contains(A_SILENT_PEER) && refused.message.contains(ANOTHER_PEER),
        "the refusal names the daemons that did not answer: {}",
        refused.message
    );
    assert!(
        refused.message.contains("no answer within 15 s"),
        "{}",
        refused.message
    );
}

#[tokio::test(start_paused = true)]
async fn a_forwarding_daemon_that_does_not_list_the_caller_leads_to_asking_every_peer() {
    // Given the forwarding daemon lists nothing for the caller, and another peer owns it
    let room = ACommonRoom::with(&[
        (ANOTHER_PEER, Answer::Lists(vec![])),
        (ITS_OWNER, Answer::Lists(vec![(THE_CALLER, ITS_OWNER)])),
    ]);

    // When the caller is confirmed
    let confirmed = confirm_home_caller(
        room.clone(),
        THE_CALLER,
        Some(ANOTHER_PEER),
        &room.peers(),
        confirmation_deadline(THE_FORWARD_TIMEOUT),
    )
    .await
    .expect("the real owner confirms");

    // Then the forwarding daemon was asked first, and the owner after it
    assert_eq!(room.asked().first().map(String::as_str), Some(ANOTHER_PEER));
    assert!(room.asked().contains(&ITS_OWNER.to_string()));
    assert_eq!(confirmed.owner, ITS_OWNER);
}

#[tokio::test(start_paused = true)]
async fn a_row_a_peer_reports_for_another_daemon_is_not_believed() {
    // Given a peer that lists the caller as belonging to some other daemon
    let room = ACommonRoom::with(&[(ANOTHER_PEER, Answer::Lists(vec![(THE_CALLER, ITS_OWNER)]))]);

    // When the caller is confirmed
    let refused = confirm_home_caller(
        room.clone(),
        THE_CALLER,
        Some(ANOTHER_PEER),
        &room.peers(),
        confirmation_deadline(THE_FORWARD_TIMEOUT),
    )
    .await
    .expect_err("only an owner's row about itself is believed");

    // Then the caller is refused
    assert_eq!(refused.code, Code::PermissionDenied);
}

#[test]
fn the_forwarding_daemon_is_read_from_the_senders_rpc_identity() {
    let forwarded = RequestMetadata::over(RequestTransport::LiveKit)
        .with_sender_identity(Some(format!("daemon-{ITS_OWNER}")));
    let from_a_browser = RequestMetadata::over(RequestTransport::LiveKit)
        .with_sender_identity(Some("web-alice".to_string()));

    assert_eq!(forwarding_daemon(&forwarded), Some(ITS_OWNER.to_string()));
    assert_eq!(forwarding_daemon(&from_a_browser), None);
}
